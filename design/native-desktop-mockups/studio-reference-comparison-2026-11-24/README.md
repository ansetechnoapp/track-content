# Studio de montage — Comparaison — 24 novembre 2026

## Objectif et statut

La vue **Comparaison** permet de regarder l’aperçu du montage à côté d’un à quatre lecteurs d’exemples, de synchroniser sélectivement leur transport, puis d’envoyer à l’agent des captures de frames au timecode courant. La timeline Composition reste présente sous les lecteurs.

Le choix d’interface est une proposition fondée sur le plan utilisateur et le thème existant. Les maquettes déterministes ont été produites et relues avant le code UI. Elles n’attestent pas le rendu egui ni le comportement des contrôles natifs.

## État de référence observé

- Capture Desktop live de la session `9d55b3c9-c518-48cb-b782-9a9d3dd02528`, prise par `agent-control.mjs status` puis `snapshot` sans interaction.
- Viewport egui : **1920 × 1028 points**, `pixels_per_point = 1`.
- Projet affiché : **Maison dans la forêt**, écran **Montage vidéo**, Composition sans clips; l’aperçu est noir et la timeline vide. Le menu `+ Importer` était ouvert dans le panneau Médias.
- PNG : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\538f294a92c52380537e8dcd03d677e5ce63e6930be8a373ee91a38ad9750d32.png`, SHA-256 `81470277500067bca858f3a4518d599d6e16636734b8dcd64d8051465a067a45`.
- Le code courant confirme le titre et les fonctions réutilisées : `EditingStudioView` n’a pas encore `ReferenceComparison`; `preview_panel` et `embedded_timeline_panel_ui` sont des points d’entrée `pub(super)` dans `editing_studio_composition_ui.rs`.

La capture et le code concordent pour l’état observé : il s’agit de **Montage vidéo**, pas de la nouvelle vue. Les exemples illustrés ci-dessous et les clips affichés dans la timeline sont des formes synthétiques de maquette; ils ne viennent pas du projet affiché et ne constituent pas un inventaire média.

## Maquettes déterministes

| État proposé | Image |
| --- | --- |
| Fenêtre large 1920 × 1028, quatre exemples visibles | ![Vue Comparaison large, quatre exemples synthétiques](comparison-wide-four-examples.png) |
| Fenêtre 1280 × 820, un exemple visible | ![Vue Comparaison compacte, un exemple synthétique](comparison-compact-one-example.png) |
| Fenêtre 1280 × 820, menu Médias ouvert | ![Menu Médias ouvert dans la vue Comparaison](comparison-compact-media-menu.png) |

`render-mockups.py` régénère les trois PNG avec Pillow. Les fichiers `reference_01.mp4` à `reference_04.mp4`, les métadonnées et les frames graphiques sont uniquement des fixtures visuelles synthétiques.

## Décisions de conception

- **Tâche principale :** depuis un projet Studio, choisir une ou plusieurs vidéos d’exemple, aligner leurs images courantes avec l’aperçu du montage, repérer les améliorations, les appliquer dans Composition et exporter le contexte comparatif.
- **Hiérarchie :** une barre de transport groupe le nombre de slots, le rafraîchissement Médias, la sélection de lecteurs, les pas-à-pas, la lecture globale et l’action principale de copie. Sous elle, le montage reste à gauche et les exemples à droite, séparés par un splitter. La timeline occupe en permanence le panneau inférieur.
- **Proportions :** ratio initial `0.45` pour l’aperçu et `0.55` pour les exemples, borné à `0.30..=0.70`. La grille utilise une carte, deux cartes en colonnes quand la largeur locale atteint 760 points, ou une grille 2 × 2 pour trois/quatre slots.
- **Densité compacte :** la barre supérieure se réorganise en deux rangées quand elle ne tient plus. Les commandes restent nommées et disponibles; elles ne sont pas remplacées par un menu implicite. La grille passe à une colonne lorsque les cartes ne peuvent pas conserver une largeur utile.
- **Thème :** reprend les jetons du thème Studio clair/sombre. Pour le clair montré : `APP_BG #f6f7f9`, `PANEL #ffffff`, `PANEL_HEADER #f5f7f9`, `SEPARATOR #d8dce1`, `TEXT #1f2328`, `TEXT_MUTED #555d66`, `ACCENT #0e7490`, `ACCENT_BG #d8eff3`; lecteur noir; familles de clips existantes pour la timeline. Le texte courant reste au corps egui 12–13 points, titres de panneau 13–14 points, marges et espacements sur une base de 4–8 points.
- **Médias :** le menu `Médias` regroupe les Références du projet et les Vidéos du montage; son action Importer copie vers `01_sources/references/`. L’image du menu montre la structure demandée, pas des fichiers réellement trouvés.
- **États de transport :** au démarrage, un slot visible, aucun lecteur armé et exemples muets. Lire sélection n’affecte que Montage et lecteurs d’exemples armés; Tout lire/Tout pause agit sur Montage et les lecteurs actifs visibles chargés. En mode Focus, le slot focalisé est le seul lecteur exemple actif pour le transport groupé et le partage global. Les slots écartés sont mis en pause et désarmés sans effacer leur source ou leur timecode.
- **Boucle et audio :** les contrôles individuels restent dans la carte concernée. A, B et Boucle affichent l’état A–B; l’audio d’un exemple devient solo et les autres exemples sont muets. Si l’option **Couper Montage en solo** est activée, l’état audio antérieur du Montage est restauré à la fin du solo, à la désactivation de l’option, à la sortie de Comparaison et au changement de projet.
- **Partage :** l’action principale capture Montage et les exemples armés (ou les exemples visibles chargés si aucun n’est armé), puis affiche le résultat ou l’emplacement du dossier. Copier depuis une carte cible le montage et cet exemple seulement.

## Inventaire interactionnel proposé

| Contrôle | Emplacement | Action / état |
| --- | --- | --- |
| `[1] [2] [3] [4]` | Barre supérieure, gauche | Définit le nombre de cartes visibles; un slot au départ. |
| `Médias` / `↻ Médias` | Barre supérieure ou menu de carte | Rafraîchit le catalogue; la liste distingue Références du projet et Vidéos du montage. |
| `Montage` | Barre supérieure, centre | Arme ou désarme le lecteur de Composition pour le transport groupé. |
| `Lire sélection` / `Pause sélection` | Barre supérieure, centre | Démarre ou met en pause uniquement les lecteurs armés; inactif sans lecteur armé chargé. |
| `Prec. 1f`, `Suiv. 1f` | Barre supérieure et carte | Avance ou recule chaque lecteur armé à son propre débit d’images. |
| `Tout lire`, `Tout pause` | Barre supérieure, centre | Action globale explicite sur Montage et tous les exemples visibles chargés. |
| `Copier comparaison (1 clic)` | Barre supérieure, droite | Exporte les PNG exacts, le manifeste, le résumé et le prompt; présente le feedback de partage. |
| `Médias` (carte) | En-tête de carte | Ouvre la liste, Importer, les références projet et les vidéos de Composition. |
| `Focus` / `Grille` | En-tête de carte | Agrandit un slot puis revient à la grille. |
| Vidéo / `Lire` / scrub / `Prec. 1f` / `Suiv. 1f` | Carte de l’exemple | Lecture individuelle, seek et timecode du média. Le clic sur l’image bascule lecture/pause. |
| `Lier` | Carte de l’exemple | Inclut ou exclut cet exemple du transport groupé. |
| Muet / solo audio | Carte de l’exemple | Audio muet par défaut; un exemple audible met les autres exemples en solo. |
| `A`, `B`, `Boucle` | Carte de l’exemple | Pose les bornes au playhead et active/désactive le retour A–B. |
| `Copier` | Carte de l’exemple | Partage ciblé Montage ↔ ce slot. |
| Timeline Composition | Bandeau inférieur | Garde le curseur, les pistes et les opérations d’édition du montage accessibles sans changer de vue. |

Les menus doivent conserver le focus sur leur déclencheur à l’ouverture, permettre l’activation clavier et au pointeur, puis restaurer le focus à la fermeture. Les états chargement, vide, erreur d’inspection/import, slot masqué, focus et résultat de copie restent proches de la commande concernée. Le comportement clavier, la restitution audio et les menus réels restent à vérifier dans la fenêtre Desktop.

## Critères de revue visuelle

- Vérifier les largeurs locales juste avant et après le seuil de 760 points, avec 1, 2, 3 et 4 slots.
- À 1920 × 1028 et 1280 × 820, vérifier qu’aucun contrôle supérieur, timecode, scrubber ou carte ne passe sous la timeline.
- Tester menu Médias ouvert, état vide, erreur de média, focus d’un slot et résultat de partage; garder le ratio vidéo et signaler les états synthétiques.
- Mesurer les points réellement disponibles et `pixels_per_point`; ces tailles de fenêtres ne prouvent pas la prise en charge de tous les facteurs DPI ou des docks latéraux.
- Le screenshot initial est un framebuffer live du montage existant. Les captures diagnostiques post-build ci-dessous servent de preuve de rendu pour Comparaison; elles ne valident pas à elles seules les actions natives ou l’accessibilité clavier.

## Résultat post-build — 24 novembre 2026

Le build `gui-diagnostics` a été compilé dans `native/track-content-desktop/target/comparison-gui-diagnostics/debug/track-content-desktop.exe`, sans remplacer l’exécutable Desktop déjà ouvert. Son SHA-256 est `dc891f414998815d124224ca36127b295c836e35f76ec1541673894f3f35b17f`. Les captures utilisent exclusivement la fixture synthétique `broll-assembly`; les quatre manifestes indiquent `fixtureRevisionUnchanged: true`.

| État capturé | Capture | SHA-256 du PNG |
| --- | --- | --- |
| Un lecteur — 1920 × 1028 | [PNG](implementation-captures-final-rerun-2026-11-24/one-wide/editing-studio-comparison.png) | `030369c2b0c1083e5cd57fbaaece1bd035121a68ffffda863eceeaaa5699bae6` |
| Un lecteur — 1280 × 820 | [PNG](implementation-captures-final-rerun-2026-11-24/one-compact/editing-studio-comparison.png) | `6fcfaf30e536a4b5eb42ab2e8d4f085efec90ceaba284fcd826c4ad806cd98fa` |
| Quatre lecteurs — 1920 × 1028 | [PNG](implementation-captures-final-rerun-2026-11-24/four-wide/editing-studio-comparison-four.png) | `58545d2e794473676a09db3e7b5387117fd215699a8fb26a26e29dc3bd2c66c6` |
| Quatre lecteurs — 1280 × 820 | [PNG](implementation-captures-final-rerun-2026-11-24/four-compact/editing-studio-comparison-four.png) | `080ed43032a42265798bc69ad37b55e1839af6626472dd318e0e4d94256aaf49` |

![Comparaison compacte avec quatre lecteurs et timeline visible](implementation-captures-final-rerun-2026-11-24/four-compact/editing-studio-comparison-four.png)

L’inspection visuelle des quatre états confirme que la composition reste à gauche, que la grille conserve une à quatre cartes selon la sélection et que la timeline reste visible sous les lecteurs. À 1280 × 820, les contrôles et timecodes des quatre cartes restent dans leur zone au-dessus de la timeline.

**Limite du lecteur observée :** les vidéos de référence restent noires avec l’état « Préparation du lecteur… » dans ces fixtures décodées. Le rendu de la composition de démonstration, les libellés, la grille et la disposition sont visibles, mais cette capture ne prouve ni l’extraction d’images ni la lecture des vidéos de référence. Les manifestes indiquent aussi `actionParityTested: false`, `humanApprovalTested: false` et `releasePackageTested: false`; menus natifs, audio, clavier, partage et paquet de publication restent donc à qualifier dans l’application.

## Audit et correctifs — 24 novembre 2026

La revue de code a trouvé puis corrigé les défauts suivants :

- **Partage du montage :** la capture d’une comparaison prend désormais le viewport egui et recadre le rectangle de l’aperçu Montage. Le PNG représente donc les couches réellement compositées à l’écran, au lieu d’une seule source vidéo ou image de la timeline. Le recadrage est couvert par un test de pixels synthétiques. L’ancien chemin d’extraction utilisé par les autres appels résout également les chemins d’assets et signale explicitement l’absence de frame décodable.
- **Changement de source :** le lecteur efface le seek en attente de l’ancien média, puis borne les seeks de référence à la dernière image décodable.
- **Fin de média :** les captures et les pas d’image d’exemple s’arrêtent avant l’EOF; le manifeste conserve le timecode corrigé.
- **Audio solo :** l’état précédent du mute Montage est enregistré et restauré quand il n’y a plus d’exemple solo, quand l’option est coupée, quand Comparaison est quittée ou avant un changement de projet.
- **Focus :** les slots hors focus sont arrêtés et désarmés; lecture groupée, lecture « Tout » et partage global utilisent seulement les slots actifs.
- **Rafraîchissement :** si Médias est actualisé pendant un scan, son ancien résultat est rejeté et un nouveau scan part à la fin du scan en cours.

**Validation Rust verrouillée :** `cargo check --locked --offline` et `cargo build --locked --offline` passent pour le binaire `track-content-desktop` avec `gui-diagnostics`. Quatre filtres ciblés exécutent 15 tests, sans échec (14 cas distincts; le test du recadrage est exécuté une seconde fois par le filtre `comparison_`). Les avertissements émis concernent du code inutilisé dans d’autres modules.

**Preuve post-build finale :** les quatre captures et manifestes ci-dessous proviennent du même binaire `gui-diagnostics`, SHA-256 `7c576cdfeaf3f1e91936e9bcfb6fe45b36b8e51931bf602aa89a00c883d762a9`. La fixture est synthétique (`broll-assembly`); les manifestes confirment `fixtureRevisionUnchanged: true`. Les quatre états ont été inspectés manuellement pour les libellés, le clipping et la visibilité de la timeline.

| État capturé | Capture | SHA-256 du PNG |
| --- | --- | --- |
| Un lecteur — 1920 × 1028 | [PNG](implementation-captures-final-audit-7c576-2026-11-24/one-wide/editing-studio-comparison.png) | `3daf84ca027ad29a4d7183aef04e29587b12e8edb1f3521ad858d38d4c0a4255` |
| Un lecteur — 1280 × 820 | [PNG](implementation-captures-final-audit-7c576-2026-11-24/one-compact/editing-studio-comparison.png) | `dfdb9b61b081fae5bc290552e9f21b71402a536c0ce43fe2af1c5854a2509a0e` |
| Quatre lecteurs — 1920 × 1028 | [PNG](implementation-captures-final-audit-7c576-2026-11-24/four-wide/editing-studio-comparison-four.png) | `ab2f0832eece16a9ea5fcc1f7b7beb7b41294dd25facb34482a03ead01858a93` |
| Quatre lecteurs — 1280 × 820 | [PNG](implementation-captures-final-audit-7c576-2026-11-24/four-compact/editing-studio-comparison-four.png) | `f4ccbaa63bfd439b2596e2aacfac623d9e07eab09fff423cc2ad842c0b5e8b7b` |

**Limites maintenues :** les cartes d’exemple montrent « Préparation du lecteur… » dans la fixture, donc la lecture native et le décodage de sources réelles ne sont pas prouvés par ces images. Le clic sur Copier n’a pas été testé de bout en bout dans la fenêtre; les tests prouvent le recadrage, la borne EOF et l’écriture du bundle avec PNG synthétiques. Les manifestes gardent `actionParityTested: false`, `humanApprovalTested: false` et `releasePackageTested: false`.
