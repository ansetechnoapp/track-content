# Vue « Rythme » — 22 novembre 2026

## Statut

Fiche de conception et de livraison de la vue **Rythme**. Les maquettes déterministes ci-dessous sont les propositions pré-code; la revue des captures post-build du 22 novembre figure dans la section de validation.

![Habillage B-roll en disposition large](proposal-broll.png)

![Teaser intégré au panneau](proposal-recap.png)

![État de rendu du teaser](proposal-recap-progress.png)

![Création d'un séquenceur d'images](proposal-sequencer-create.png)

![Séquenceur sélectionné et éditable](proposal-sequencer-selected.png)

![Disposition compacte à 980 × 680](proposal-broll-compact-980x680.png)

## Tâche principale

Depuis le Studio de montage et un projet actif, ouvrir **Rythme**, choisir **Habillage B-roll**, **Teaser / Récapitulatif** ou **Séquenceur d'images**, régler les options utiles puis insérer ou modifier le résultat dans la Composition. Le lecteur central et la timeline montrent le même montage. **Ctrl+Z** récupère les changements Composition; **Échap** annule une prévisualisation B-roll.

## Preuves de référence

- La capture live du Desktop était exploitable par l'API, mais son viewport ne mesurait que **160 × 28 points**. Elle ne permettait pas d'inspecter le Studio et n'est pas utilisée comme preuve visuelle.
- La base lisible [1280 × 820](baseline-synthetic-1280x820.png) et son [manifest](baseline-synthetic-snapshots.json), puis la base [980 × 680](baseline-synthetic-980x680.png) et son [manifest](baseline-synthetic-980x680-snapshots.json), sont des **captures diagnostiques synthétiques** du bundle 82bbda76499e6b2bf7b9abb95924d2d806f059af7e97708d95165d191bd965c5, avec la fixture missing-media. Elles montrent l'écran Montage vidéo, un aperçu noir de préparation, un clip texte sélectionné, deux médias de démonstration manquants et la timeline. La fixture est restée inchangée; aucun projet utilisateur n'a été chargé ou modifié.
- Le code de base associe déjà lecteur, inspecteur et timeline dans editing_studio_composition_ui.rs. B-roll est lancé depuis le panneau Médias; son ruban rejoint la timeline. Le configurateur teaser est une modale. L'inspecteur séquenceur est à droite.
- Les propositions remplacent uniquement le panneau de travail gauche en largeur bureau; le lecteur, l'inspecteur standard et la timeline reprennent les surfaces visibles de la capture. Le contenu de la nouvelle vue vient des décisions utilisateur, pas de la capture baseline.

## Spécification de la page

### Disposition large

Le Studio conserve sa navigation de vues existante. La vue Rythme garde trois zones au-dessus de la timeline Composition : panneau générateur à gauche, lecteur central, inspecteur standard à droite. Des séparateurs verticaux permettent d'ajuster les panneaux. La timeline reste en bas et conserve le playhead, les pistes, les marqueurs, les raccourcis et l'historique communs.

Le panneau gauche expose trois onglets segmentés : **Habillage B-roll**, **Teaser / Récapitulatif**, **Séquenceur d'images**. Les outils partagent la Composition et ne créent pas une deuxième timeline.

### Disposition compacte

À 980 × 680, le Studio existant passe à une navigation de panneaux compacte au-dessus de la timeline. La maquette conserve ce schéma avec **Générateurs**, **Aperçu** et **Inspecteur**; la timeline reste visible. Dans **Générateurs**, les trois onglets d'outil restent accessibles. Cette disposition reprend l'adaptation actuellement visible dans le Studio et ne prétend pas couvrir toutes les échelles DPI ou tous les docks ouverts.

### Habillage B-roll

- Sources vidéo déjà présentes dans la Composition et fichiers découverts dans 01_sources/b-roll; action **+ Ajouter des fichiers vidéo…**.
- Stratégie **Voix off**, **Cadence fixe** ou **Remplir In/Out**; la cadence fixe va de 0,6 à 5,0 s par pas de 0,1 s.
- Cadrage **Remplir · Center Crop** ou **Adapter · fond flou**; rush insuffisant **Boucler les rushs** ou **Couverture partielle**.
- **Piste cible** avec piste visuelle disponible, prévisualisation fantôme et action **✓ Appliquer l'habillage B-roll (Entrée)**. **Échap** annule le mode.

### Teaser / Récapitulatif

- Faisabilité par nombre de rushs visibles; périmètre **Toute la timeline visible**, **Sélection uniquement** ou **Une piste spécifique**.
- Quatre cartes : **Flash Zapping**, **Pellicule**, **Mosaïque**, **Cartes d'enquête**.
- Durée **2 s**, **3 s**, **5 s**; option **Bruitages intégrés**; insertion **À la tête de lecture** ou **Au début du montage**.
- **GÉNÉRER ET INSÉRER SUR LA TIMELINE**, avec état de progression dans le même panneau et **Arrêter le rendu**. Aucun modal n'est dessiné.
- Un clip teaser sélectionné charge sa recette et affiche **Regénérer** et **Changer de style**.

### Séquenceur d'images

- Sans séquenceur sélectionné : sélection d'images du projet/Composition, layout initial, cadence de 0,25 à 3,0 s, puis **Créer le séquenceur d'images à la tête de lecture**.
- Avec un séquenceur sélectionné : inspecteur à gauche, layouts, cadence, calage voix/repères, slots ordonnés et modes Cover/Contain; **Décomposer en clips d'images libres** reste une seule mutation annulable.
- Le modèle actuel contient neuf layouts, mais l'inspecteur désactive **Preuve chiffrée** et **Révélation CTA** en attendant les champs de contenu correspondants. La maquette les garde visibles et désactivés; elle ne les présente pas comme rendus fonctionnels.
- Les réglages de mouvement et de transition sont conservés, mais le code actuel indique que leur rendu animé n'est pas pris en charge. L'implémentation ne doit pas les annoncer comme actifs.

## Revue de conception

Le but principal est d'atteindre les trois générateurs sans perdre le montage affiché. Les options restent près de leur résultat : configuration à gauche, aperçu au centre, propriétés à droite et insertion sur la timeline. Les options rééditables du teaser et du séquenceur restent dans un panneau défilant plutôt que dans une seconde fenêtre. Les états sélectionnés utilisent les accents déjà présents (cyan pour l'action/Composition, violet pour le séquenceur); aucun nouveau thème ou mouvement décoratif n'est proposé.

La page est dense. Les onglets limitent les options simultanées; un défilement vertical conserve les groupes avancés. La capture compacte montre une seule grande surface de travail à la fois pour garder la timeline lisible. Les maquettes ne démontrent pas le focus clavier, les annonces accessibles, les interactions ou le comportement des menus.

## Validation de l'implémentation — 22 novembre 2026

### Audit du code

- Le build final `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` réussit. Le binaire diagnostique side-by-side est `abd10b761d7822eff660b59dd8f2090e13ab09044bbfdbed95f4994e9f5c3608`; SHA-256 `1b26ac14b3aa61eef28136cd953a0f5ce64474fcc4991bafdf3e9df87ede616c` (83 905 024 octets). Il n’a pas été activé.
- `cargo test --bin track-content-desktop --no-run` compile le banc de tests final. Les tests `broll_assembly_is_rejected_while_a_media_import_is_pending` et `selecting_a_teaser_recipe_opens_its_settings_once` passent lorsqu’ils sont exécutés directement dans le binaire de test (`1/1` chacun). L’invocation filtrée via `cargo test` a fermé avec le code Windows `0xFFFFFFFF` avant d’afficher les tests; l’exécution directe confirme les deux assertions.
- `git diff --check` passe. L’audit a corrigé la validation B-roll pendant chargement/sauvegarde/import, le chargement unique d’une recette teaser sélectionnée, le libellé des commandes B-roll et le retry Windows. Le module dédié est [editing_studio_rhythm_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_rhythm_ui.rs); le routage réutilise le lecteur et la timeline Composition.
- La revue visuelle a révélé que les styles du teaser élargissaient le panneau gauche et repoussaient l’inspecteur. La zone défilante est désormais bornée en largeur et les quatre cartes utilisent une grille stable à deux colonnes; la capture finale large confirme les trois zones.
- **Preuve chiffrée** et **Révélation CTA** restent désactivés car le modèle et le renderer attendent encore leurs champs dédiés. Les autres réglages teaser qui dépassent la hauteur disponible restent accessibles par défilement.

### Revue visuelle

Six captures du même build diagnostique final, sur fixture synthétique, ont été inspectées :

| Outil | 1280 × 820 | 980 × 680 |
|---|---|---|
| Habillage B-roll | [capture](post-audit-corrected-2026-11-22/broll-wide-final-1280x820/editing-studio-montage-video.png) · [manifest](post-audit-corrected-2026-11-22/broll-wide-final-1280x820/snapshots.json) | [capture](post-audit-corrected-2026-11-22/broll-compact-final-980x680/editing-studio-montage-video.png) · [manifest](post-audit-corrected-2026-11-22/broll-compact-final-980x680/snapshots.json) |
| Teaser / Récapitulatif | [capture](post-audit-corrected-2026-11-22/recap-wide-grid-layout-1280x820/editing-studio-montage-video.png) · [manifest](post-audit-corrected-2026-11-22/recap-wide-grid-layout-1280x820/snapshots.json) | [capture](post-audit-corrected-2026-11-22/recap-compact-final-980x680/editing-studio-montage-video.png) · [manifest](post-audit-corrected-2026-11-22/recap-compact-final-980x680/snapshots.json) |
| Séquenceur d’images | [capture](post-audit-corrected-2026-11-22/sequencer-wide-final-1280x820/editing-studio-montage-video.png) · [manifest](post-audit-corrected-2026-11-22/sequencer-wide-final-1280x820/snapshots.json) | [capture](post-audit-corrected-2026-11-22/sequencer-compact-final-980x680/editing-studio-montage-video.png) · [manifest](post-audit-corrected-2026-11-22/sequencer-compact-final-980x680/snapshots.json) |

Les trois générateurs gardent la timeline unifiée visible; la capture teaser large montre le panneau, le lecteur central et l’inspecteur standard à droite. Chaque manifest indique le même SHA d’exécutable, `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`; aucune fixture n’a touché un projet utilisateur. L’aperçu affiche « Préparation… » avec ces médias synthétiques : les captures ne qualifient pas le décodage ni le rendu d’une vraie vidéo. Les options teaser sous les quatre cartes (son et destination) sont dans la zone défilante; leur action de défilement n’a pas été rejouée.

### Vérifications interactives restantes

Il n’y avait pas de fenêtre Desktop vivante disponible (`agent-control status` : aucune session), donc les captures sont des preuves framebuffer diagnostiques, pas des essais d’interaction. Les clics, le scroll, l’application/annulation B-roll, le rendu/arrêt et la reprise du teaser, la création/décomposition du séquenceur, Espace, Ctrl+B et Ctrl+Z, la lecture réelle, un build Release et l’activation restent à vérifier en fenêtre interactive. Les états d’erreur, listes vides, DPI et docks ouverts restent également à qualifier.
