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
