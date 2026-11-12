# Barre de lecture de Montage vidéo — timecode compact — 11 novembre 2026

## Résultat et périmètre

Cette correction cible **Studio de montage → Montage vidéo**, dans une fenêtre de **980 × 780 points** avec le panneau **Projets** ouvert. Elle corrige le rang des commandes de lecture sous l’aperçu sans changer les actions ni les icônes : Lecture, Arrêt, image précédente, image suivante, curseur temporel, timecode et plein écran.

Le but du parcours est de lire le montage, de vérifier où se trouve la tête de lecture et de la déplacer précisément. La composition générale conserve le panneau de travail à gauche, l’aperçu au centre, l’Inspecteur à droite et la timeline en bas. C’est aussi la structure présentée dans les guides officiels de [CapCut Desktop](https://www.capcut.com/resource/how-to-use-capcut-on-pc) et de [son éditeur PC](https://www.capcut.com/resource/how-to-use-capcut); ces sources décrivent les fonctions et le placement relatif, pas un jeu de pixels ou d’icônes à recopier.

## État observé et preuves

- La capture de départ est une **capture diagnostique synthétique**, issue du bundle `62af67959b552f24b8bb42147a0f36ac6c4cd9c4e2f504c6c1581d3171ffa065`, SHA-256 exécutable `5cf8976149028e90d8515b50a10c22fbb2230057b103cf6b0739ef909b021418`. Son viewport est 980 × 780, `pixels_per_point = 1`; la composition et son titre sont fictifs.
- Capture complète : [`montage-video-compact-1`](../studio-workspace-strip-cleanup-2026-11-06/post-build-2026-11-11/montage-video-compact-1/editing-studio-montage-video.png). Le PNG natif ne contient pas les pixels de la WebView2 enfant.
- La capture montre les quatre boutons **Lecture**, **Arrêt**, **Image précédente**, **Image suivante** à gauche du curseur. À droite, le libellé `00:09.000 / 00:16.000` est coupé au bord de l’aperçu et le contrôle **Plein écran** n’est plus visible.
- Dans `src/app/editing_studio_composition_ui.rs::transport_controls`, le calcul de largeur gauche ne compte que **Lecture** et **Arrêt**. Les boutons d’image précédente/suivante et leurs intervalles sont ensuite ajoutés, ce qui pousse le curseur, le timecode et plein écran au-delà du rectangle alloué. Le curseur prend en plus une largeur minimale même si les commandes fixes n’entrent plus.
- L’état initial de la session Desktop n’a pas été modifié. `agent-control.mjs status` indiquait Navigateur comme écran actif; les deux snapshots en lecture seule ont expiré. Le contrôle visuel de cette maquette s’appuie donc sur la capture diagnostique du build identifié et l’implémentation correspondante.

## Maquette pré-code

![Maquette compacte avec commandes de lecture conservées et timecode entièrement visible](mockup/montage-video-preview-transport-980x780.png)

La maquette reprend la capture synthétique complète. Elle garde les quatre boutons à leur emplacement, réduit uniquement la largeur du curseur afin de réserver le timecode complet et rend à nouveau visible la même icône **Plein écran** que l’en-tête. Le temps affiché reste `00:09.000 / 00:16.000`; aucune précision n’est sacrifiée pour compacter la rangée.

Le rendu déterministe est reproductible avec `node render-mockup.mjs`. Il réutilise la capture locale de référence et extrait l’icône existante de cette capture; aucune image générée ne remplace les éléments d’interface.

## Critères d’acceptation

1. Les commandes Lecture, Arrêt, Image précédente et Image suivante restent visibles et conservent leurs actions, infobulles et noms accessibles.
2. La largeur réservée au groupe gauche compte les quatre boutons et leurs espaces; le curseur occupe seulement la largeur restante.
3. Le timecode courant et la durée restent entiers, sans recouvrir ni pousser hors du panneau le contrôle **Plein écran**.
4. La largeur réservée au timecode reste stable quand la tête de lecture traverse une limite de chiffres.
5. Le comportement à 1920 × 1028 et la géométrie de la timeline ne changent pas.

## Contrôle après modification

La compilation, la capture diagnostique post-build à 980 × 780, la comparaison 1920 × 1028 et les limites constatées seront consignées après l’implémentation. La capture native ne qualifie ni l’image décodée par WebView2, ni les clics, le clavier, le tactile ou les changements de DPI.
