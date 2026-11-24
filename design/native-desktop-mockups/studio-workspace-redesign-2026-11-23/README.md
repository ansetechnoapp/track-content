# Refonte du Studio de montage — 23 novembre 2026

Cette proposition refond les huit destinations déclarées sous **VUES DU STUDIO** dans l’application native. Elle reprend la séparation des tâches de DaVinci Resolve (navigation persistante, espace montage partagé, traitement audio dédié, revue du rendu), sans reprendre ses fonctions d’étalonnage, Fusion, collaboration ou de gestion de médias qui n’existent pas dans Track Content.

Recherche vérifiée dans les sources officielles Blackmagic Design : [page DaVinci Resolve](https://www.blackmagicdesign.com/products/davinciresolve), [Edit](https://www.blackmagicdesign.com/products/davinciresolve/edit), [Cut](https://www.blackmagicdesign.com/products/davinciresolve/cut/), [Fairlight](https://www.blackmagicdesign.com/products/davinciresolve/fairlight) et [manuel de référence 21.1](https://documents.blackmagicdesign.com/UserManuals/DaVinciResolveReferenceManual.pdf). Les principes repris sont la navigation par tâche, les espaces spécialisés gardant le contexte du projet, les commandes fréquentes à proximité de leur média/timeline et une surface d’aperçu distincte. Le contenu produit reste limité aux fonctions réellement présentes dans Track Content.

## État et preuves

- **Code source actuel :** `Screen::EditingStudio` et ses huit vues (`native/track-content-desktop/src/app.rs`, `src/app/editing_studio_editor_ui.rs`, `src/app/app_state.rs`). Le détail des propriétaires, états et actions est dans [la spécification d’implémentation](implementation-spec.md).
- **Captures de référence :** huit PNG du build `gui-diagnostics`, viewport demandé **1280 × 820**, états synthétiques isolés dans `baseline/`. La build a été compilée depuis le source présent le 23 novembre, après ajout du seul alias diagnostique `editing-studio-rhythm`. Chaque manifeste indique que la révision de fixture est inchangée et que la parité des actions n’a pas été testée.
- **Implémentation visuelle :** le thème commun du Studio et les capsules de navigation utilisent maintenant la palette graphite/cyan et la hiérarchie de surfaces définies dans la spécification. Les composants et leurs actions restent les propriétaires fonctionnels recensés dans cette fiche.
- **Fenêtre Desktop vivante :** absente (`agent-control status` renvoie `running:false`). Aucune image de cette fiche ne prétend montrer une session utilisateur ou une build Release.
- **Comparaison des captures et des maquettes :** voir [l’audit visuel](evidence-review.md). Les données montrées sont celles des fixtures diagnostiques; les images locales et le patron vidéo sont explicitement synthétiques. Les erreurs de média, l’écran « Préparation… », la planche vide et les compteurs restent visibles au lieu d’être remplacés par de faux exemples.

## Maquettes proposées

Chaque image est une composition déterministe Pillow avec le cadre Windows, les libellés exacts, les états et le shell proposés. La mention de données synthétiques est décrite dans ce document, pas dessinée comme un nouveau contrôle produit.

| Vue | Maquette |
|---|---|
| Montage vidéo | ![Maquette Montage vidéo](proposal/montage-video.png) |
| Timeline | ![Maquette Timeline](proposal/timeline.png) |
| Texte | ![Maquette Texte](proposal/texte.png) |
| Audio | ![Maquette Audio](proposal/audio.png) |
| Visuels | ![Maquette Visuels](proposal/visuels.png) |
| Rythme | ![Maquette Rythme](proposal/rythme.png) |
| Frame sélectionnée | ![Maquette Frame sélectionnée](proposal/frame-selectionnee.png) |
| Lecteur vidéo | ![Maquette Lecteur vidéo](proposal/lecteur-video.png) |

Le fichier [render-mockups.py](render-mockups.py) régénère les huit images. Le concept ImageGen est conservé à part dans [visual-direction-concept.png](visual-direction-concept.png) : il donne seulement une piste de densité et de contraste. Ses pixels ne servent pas aux maquettes exactes, car il ne peut garantir ni les libellés ni les contrôles du produit.

## Cockpit permanent et suppression des sas — 23 novembre 2026

Cette extension applique le plan d’implémentation Cockpit CapCut aux deux états vides concernés. Les références pré-implémentation sont des captures du build `gui-diagnostics` SHA-256 `3745e2b10005647cd516a30efac3a53518b19c02f706e3893ff1e5652a51d69f`, à **1280 × 820**, avec la fixture synthétique `empty-workspace`. Celle-ci ouvre un projet de diagnostic sans injection de composition ni de document Visuels. Le Desktop vivant était arrêté; ces captures représentent donc le code local, pas une session utilisateur.

| État | Capture actuelle | Maquette proposée |
|---|---|---|
| Montage vidéo sans composition sauvegardée | [PNG](pre-implementation-cockpit/baseline-montage-video/editing-studio-montage-video.png) | ![Cockpit Montage vidéo](proposal/cockpit-montage-video-empty.png) |
| Visuels sans document enregistré | [PNG](pre-implementation-cockpit/baseline-visuels/editing-studio-script-visuals.png) | ![Cockpit Visuels](proposal/cockpit-visuels-empty.png) |
| Zone de texte du document libre | — | ![Script et passages](proposal/cockpit-visuels-script.png) |

La comparaison du code et des captures montre que le premier état est actuellement arrêté avant les quatre panneaux, au centre « Crée ton montage vidéo ». Dans la maquette, le même espace s’ouvre sur Médias, Lecteur, Inspecteur et Timeline; l’import reste une action de bibliothèque, le choix 16:9/9:16 reste dans Détails et le message de dépôt est peint dans la zone des pistes pour garder ses interactions. Dans Visuels, les cartes Option A/B cèdent la place aux onglets existants, à la galerie et à la timeline déjà codées. La seconde vue de proposition couvre l’onglet Script & Passages, accessible dans le même document libre. L’action d’import depuis un montage est intégrée à la barre supérieure.

Les images sont déterministes et dessinées par [render-cockpit-mockups.py](render-cockpit-mockups.py). Le contrôle visuel confirme la correspondance des libellés demandés, du shell et des panneaux avec les références locales; les images constituent la cible de la revue de fidélité post-build.

### Vérification après implémentation

Le build `gui-diagnostics` final porte le SHA-256 exécutable `762153faefd0bc99b329fa87a4a77f0c13a0a9a14753af3388b5dbe9adc6d39c` (bundle `db2b724d5df2e7b551d2091fcc61e264341be751163c2c8e478c4c674ebc6429`). Les captures sont des fixtures synthétiques isolées à **1280 × 820**; leurs manifestes indiquent `fixtureRevisionUnchanged: true`. Le contrôle visuel confirme les quatre panneaux, `Montage 1`, `Piste 1`, le ratio dans **Détails**, l’import de médias et l’invite de timeline. Dans Visuels, la galerie vide reste lisible à côté de la tuile d’import, l’action d’import depuis un montage apparaît dans la barre supérieure, et les commandes de transfert sont différées jusqu’à l’existence d’un candidat, d’un placement, d’un reçu ou d’une opération à réconcilier.

| Surface | Capture après implémentation |
|---|---|
| Montage vidéo | [PNG](post-build-cockpit-final-state/montage-video/editing-studio-montage-video.png) |
| Visuels | [PNG](post-build-cockpit-final-state/visuels/editing-studio-script-visuals.png) |

Le Desktop vivant était arrêté; aucune interaction native n’a été exécutée, le glisser-déposer et les clics n’ont donc pas été validés par geste. La capture Montage vidéo laisse environ 160 px de fond inutilisé sous la piste dans ce viewport; la disposition diffère donc encore de la maquette sur la hauteur visible. Le build Release n’a pas été produit. Le manifeste et l’image diagnostique vérifient le rendu au repos uniquement.

## Direction proposée

- Navigation verticale toujours visible pour les huit vues, sous le titre exact **VUES DU STUDIO**.
- Le choix de projet reste dans le contexte partagé; **Projets** peut rester replié pour donner la largeur au travail, et **Nouveau projet / montage** reste visible.
- Dans Montage vidéo, les onglets **Séquences, Médias, Texte, Skills, Effects, Quiz, Template, Bibliothèque** restent à portée directe.
- En Montage vidéo, Timeline, Texte, Audio, Visuels et Rythme, la composition et sa timeline restent liées; chaque vue donne l’espace principal à son travail. Les contrôles de pistes (verrou, visibilité, audio), le curseur, les clips, le timecode et les actions de timeline restent accessibles.
- Frame sélectionnée et Lecteur vidéo gardent leurs parcours de revue et de commentaire, avec l’état vide ou la version affichée clairement.
- Palette graphite avec accent cyan du Studio, lignes de séparation fines et surface surélevée réservée aux groupes interactifs. L’état, le focus, le contenu sélectionné et les alertes ont des traitements différents.

Ces compositions sont une proposition de redesign, pas une étude de résultat utilisateur. Le viewport principal est 1280 × 820; des captures compactes 980 × 680 sont aussi livrées ci-dessous. La fenêtre native redimensionnée, le DPI dynamique, le dock ouvert et le déplacement entre moniteurs restent à qualifier.

## Captures post-build du viewport corrigé — 23 novembre 2026

Les 16 captures ci-dessous proviennent du même build `gui-diagnostics` (SHA-256 `2c6607b2784a07d40d079676bdc28f3edf16e46b135616b50f1558de701ecbb3`) et de fixtures synthétiques isolées. Chaque manifeste confirme `fixtureRevisionUnchanged: true`; aucune action GUI ni build Release n’a été qualifiée. L’application Desktop vivante était arrêtée. Le panneau Texte a été recapturé après correction de la rangée de zoom, qui poussait auparavant la règle et la piste sous le bas du viewport.

| Vue | 1280 × 820 | 980 × 680 |
|---|---|---|
| Montage vidéo | [PNG](post-build-2026-11-23-viewport-final-v2/wide-montage-video/editing-studio-montage-video.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-montage-video/editing-studio-montage-video.png) |
| Timeline | [PNG](post-build-2026-11-23-viewport-final-v2/wide-timeline/editing-studio-timeline.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-timeline/editing-studio-timeline.png) |
| Texte | [PNG](post-build-2026-11-23-viewport-final-v2/wide-texte/editing-studio-text-audio.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-texte/editing-studio-text-audio-compact.png) |
| Audio | [PNG](post-build-2026-11-23-viewport-final-v2/wide-audio/editing-studio-audio.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-audio/editing-studio-audio-compact.png) |
| Visuels | [PNG](post-build-2026-11-23-viewport-final-v2/wide-visuels/editing-studio-script-visuals.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-visuels/editing-studio-script-visuals-compact.png) |
| Rythme | [PNG](post-build-2026-11-23-viewport-final-v2/wide-rythme/editing-studio-rhythm.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-rythme/editing-studio-rhythm.png) |
| Frame sélectionnée | [PNG](post-build-2026-11-23-viewport-final-v2/wide-frame-selectionnee/editing-studio-frame.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-frame-selectionnee/editing-studio-frame.png) |
| Lecteur vidéo | [PNG](post-build-2026-11-23-viewport-final-v2/wide-lecteur-video/editing-studio-video.png) | [PNG](post-build-2026-11-23-viewport-final-v2/compact-lecteur-video/editing-studio-video.png) |

La revue confirme que le rail et les titres restent visibles, que les vues Montage et Timeline gardent leurs pistes à l’écran et que Visuels conserve son panneau PiP compact. Dans Texte, la règle et la piste sont maintenant visibles aux deux tailles; les captures synthétiques gardent le message d’erreur de montage et l’aperçu typographique rogné. Frame montre l’état sans image de conception et Lecteur vidéo une mire de diagnostic. Ces états sont ceux des fixtures et ne représentent pas des projets utilisateur.

Le même binaire garde aussi les projets lisibles dans le sélecteur si un dossier canonique est incomplet; il conserve l’avertissement et bloque toujours la synchronisation stricte. Le dossier `project/9142374733978` cité dans la capture n’est pas présent dans le workspace vérifié, donc son identité source reste à corriger sur le registre qui l’héberge.

### Audit correctif — 23 novembre 2026

Un audit après implémentation a corrigé cinq défauts de persistance, de feedback d’import, de reprise Windows, de conservation du ratio ancien et de seuil compact Frame Review. La suite native compte **1 353 tests réussis, 0 échec et 4 ignorés**. Les nouvelles captures et leurs SHA-256 sont consignés dans [l’audit correctif](audit-correction-2026-11-23.md); elles proviennent du bundle diagnostique `81388d6c465077af72e8ef195d4d61f07efb5e100c9f72f419d017db27774953`, après revue visuelle. La bande vide d’environ 160 px sous la timeline Montage persiste. Les interactions natives et le build Release ne sont toujours pas validés.