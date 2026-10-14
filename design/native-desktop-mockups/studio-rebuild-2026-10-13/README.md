# Studio de montage — refonte ciblée du 13 octobre 2026

Cette refonte porte uniquement sur l’interface native `Studio de montage`. Les rendus, commentaires, frames, validations, fichiers et règles d’accès existants restent les sources des données et des actions. Aucune commande d’import/export ou d’édition de composition ne devient active.

Le [correctif ciblé du 14 octobre](../studio-reader-width-2026-10-14/README.md) aligne le panneau des commandes sur le cadre vidéo 16:9 et documente le repli des commandes aux tailles compactes.

## Point de départ vérifié

- [Studio vide actuel — 1600 × 1000](baseline/current-empty-1600x1000/editing-studio.png) montre l’interface avant refonte.
- [Revue vidéo actuelle — 1600 × 1000](baseline/current-review-1600x1000-profile-fix/editing-studio.png) est capturée avec une vidéo de mires synthétique, un commentaire et sa preuve PNG. Le lecteur est visible et son timeline multipiste proposé est encore en lecture seule.
- [Planche de frames actuelle — 1600 × 1000](baseline/current-design-board-1600x1000/editing-studio-design.png) est capturée avec quatre images synthétiques et trois scènes depuis le build `gui-diagnostics` du checkout courant. Elle confirme la planche récente dans l’UI actuelle : bibliothèque fixe à gauche, frame au centre, commentaires à droite et planche peu haute sous le lecteur.
- Les captures de référence utilisent un profil temporaire local et des projets/médias synthétiques. Elles n’ouvrent pas les données ni les médias de production.
- `baseline/current-review-1600x1000-highmem` conserve la capture ratée où le décodeur n’a pas obtenu son budget hérité. Elle n’est pas une référence visuelle; utiliser `current-review-1600x1000-profile-fix`.

Le défaut de composition à corriger est structurel : les images de conception et la revue d’un rendu partagent le même écran à trois colonnes, puis se disputent une bande inférieure avec la fausse multipiste. Les scènes, l’image retenue, la discussion et la lecture n’ont pas de hiérarchie assez nette. Le panneau de bibliothèque occupe en permanence une part de l’écran, y compris quand l’utilisateur examine une image ou une remarque.

## Nouvelle organisation

La barre d’espace conserve les quatre libellés déjà présents et les traite comme quatre vues de travail distinctes :

1. **Frames de conception** — écran d’entrée et planche pleine largeur, groupée par scène. Les vignettes plus grandes portent le statut et la version; la sélection conduit à la revue détaillée. Aucun lecteur vidéo ni aucune piste de montage ne concurrence la planche.
2. **Frame sélectionnée** — revue concentrée d’une image, avec l’image la plus grande possible, ses trois notes de direction visuelle et le panneau complet de commentaires, d’annotations et de décisions.
3. **Lecteur vidéo** — lecture du rendu et revue des remarques liées aux images. Le lecteur prend l’espace principal; les commentaires et leurs filtres restent à portée.
4. **Timeline** — revue du rendu avec la timeline proposée et ses marqueurs. Les commandes d’édition sans moteur restent visiblement désactivées et le rendu demeure indiqué comme lecture seule.

`Bibliothèque` s’ouvre à la demande en tiroir superposé. Ses onglets restent `Compositions`, `Assets` et `Rendus`, avec recherche, actualisation, ajout de rendu, sélection, copie et informations. Le tiroir masque temporairement le lecteur enfant WebView2 afin d’éviter qu’il recouvre la fenêtre egui.

La barre de projet garde le sélecteur et `Éditeur proposé`. `Importer des médias` et `Exporter la timeline` restent désactivés et expliqués. Sans projet, l’écran conserve l’invitation `Choisissez un projet existant` et `Ouvrir les projets`.

## Correspondance des actions

| Vue | Commandes existantes conservées |
|---|---|
| Frames de conception | Actualiser la planche; sélectionner une frame; état et versions; validation globale avec ses blocages exacts |
| Frame sélectionnée | Actualiser; Comparer; zoom −/+; Ajuster; déplacement de l’image; Corriger/Refaire/Remarque; Texte/Point/Zone; brouillon local; Publier le retour; accepter ou redemander une correction |
| Lecteur vidéo | Transport, pas à pas, déplacement temporel, volume/son/cadre/zoom; filtres de commentaires; preuve PNG; Modifier, Historique, Retirer; ajout de commentaire; sélection et demande groupée de corrections |
| Timeline | Sélection, zoom, Ajuster et marqueurs; Annuler, Rétablir, Lame, Aimant, Lier et + Piste restent désactivés tant que l’éditeur multipiste proposé n’existe pas |
| Bibliothèque | Onglets, recherche, Actualiser, Ajouter un rendu, sélectionner/ouvrir, Enregistrer une copie et Voir les informations |

Les raccourcis existants restent : Espace pour lecture/pause, flèches pour avancer d’une image, Maj + flèches pour avancer d’une seconde, Début/Fin pour les extrêmes et `C` pour un commentaire.

## Règles visuelles et mouvement

Le workspace prend un fond graphite neutre afin que la couleur des images reste dominante. Le vert menthe indique uniquement sélection et action principale; l’ambre signale les retours qui attendent une vérification. La séparation entre scène et frame est portée par les titres, les statuts et l’espace, pas par une nouvelle barre latérale.

Le changement de vue est immédiat et conserve le projet, la sélection et les brouillons. Il n’y a ni zoom animé du média ni déplacement de lecture à l’ouverture : le retour à une position temporelle précise doit rester stable. La sélection d’une frame se lit par un contour menthe persistant. Le tiroir garde un fond assombri et une limite nette; aucun mouvement décoratif n’ajoute de latence aux actions de revue.

## Maquettes proposées

- [Planche de conception — 1600 × 1000](mockups/design-board-1600x1000.png)
- [Frame sélectionnée — 1600 × 1000](mockups/frame-review-1600x1000.png)
- [Lecteur vidéo — 1600 × 1000](mockups/render-review-1600x1000.png)
- [Timeline — 1600 × 1000](mockups/timeline-review-1600x1000.png)
- [Planche compacte — 980 × 680](mockups/compact-design-board-980x680.png)
- [Bibliothèque ouverte — 1600 × 1000](mockups/library-drawer-1600x1000.png)
- [Aucun projet — 1280 × 820](mockups/projectless-1280x820.png)

Toutes les images d’exemple sont des illustrations locales synthétiques créées par [render_mockups.py](render_mockups.py). La bande ambre au bord inférieur identifie une maquette, pas un contrôle du produit.

## Reproduction des références

Le build de capture utilise la feature `gui-diagnostics`. [capture_board_baseline.mjs](capture_board_baseline.mjs) crée un projet, un registre et une planche jetables sous `%TEMP%`, puis capture le framebuffer natif. La capture du rendu de référence suit `native/track-content-desktop/packaging/test-gui-snapshots.mjs` avec un profil de ressources capable de lancer FFmpeg/FFprobe enfants. Ces outils ne réalisent pas de test d’actions ni de paquet de production.

## Implémentation et captures du build — 13 octobre 2026

La nouvelle structure est implémentée dans l’écran natif Studio de montage, sans modifier les autres écrans. La navigation mène à quatre espaces distincts : planche de frames, revue d’une frame, revue vidéo et timeline. La bibliothèque est un tiroir à la demande. La sélection et les brouillons persistent lors du changement de vue. Les contrôles d’import, d’export et d’édition multipiste restent désactivés faute de moteur ou de modèle métier correspondant; les compositions et Assets sans données affichent leur état vide.

Les captures ci-dessous sont prises après compilation du binaire gui-diagnostics; elles vérifient le rendu à 1600 × 1000 et à 980 × 680.

- Planche : [1600 × 1000](post-build-2026-10-13/design-final-v5/board-1600x1000.png), [980 × 680](post-build-2026-10-13/design-final-v5/board-980x680.png).
- Revue de frame : [1600 × 1000](post-build-2026-10-13/design-final-v5/frame-1600x1000.png), [980 × 680](post-build-2026-10-13/design-final-v5/frame-980x680.png).
- Revue vidéo : [1600 × 1000](post-build-2026-10-13/video-final-v4-wide/editing-studio-video.png), [980 × 680](post-build-2026-10-13/video-final-v4-compact/editing-studio-video.png).
- Timeline : [1600 × 1000](post-build-2026-10-13/timeline-final-v4-wide/editing-studio-timeline.png), [980 × 680](post-build-2026-10-13/timeline-final-v4-compact/editing-studio-timeline.png).
- Bibliothèque ouverte : [1600 × 1000](post-build-2026-10-13/design-final-v5/library-drawer-1600x1000.png), [980 × 680](post-build-2026-10-13/design-final-v5/library-drawer-980x680.png).
- Sans projet : [1600 × 1000](post-build-2026-10-13/projectless-final/editing-studio-empty.png).

Les captures utilisent un profil temporaire et un projet synthétique généré pour les diagnostics. Aucun projet, média, rendu ni commentaire de production n’est utilisé. Les manifestes à côté des images consignent le binaire, le profil, le viewport, la fixture et le hash. La série de planche indique qu’elle est synthétique, sans lecture des données de production ni décision utilisateur créée; les captures projetless, vidéo et timeline confirment que la fixture est restée inchangée. Pour ces dernières séries, les manifestes indiquent aussi que le paquet distribué, les actions et l’approbation humaine n’ont pas été validés. Les captures finales listées ci-dessus ont été relues visuellement.

Le build ciblé réussit avec la commande suivante depuis la racine :

    cargo build --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --target-dir native/track-content-desktop/.tmp/bookmarks-build-target

rustfmt ciblé et git diff --check réussissent. Aucun test n’a été lancé.

La [refonte du 8 octobre](../refonte-2026-10-08/GALLERY.md) reste un historique inachevé. Cette fiche et ses captures remplacent ses hypothèses d’interface pour le seul Studio, car le logiciel a évolué depuis; les autres sujets de cette ancienne refonte ne sont pas couverts ici.

