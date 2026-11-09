# Effects et partitions dynamiques — atelier Texte & audio

État : la première implémentation et ses captures diagnostiques sont conservées comme historique. **La décision d’emplacement et d’usage d’Effects est remplacée par la correction du 6 novembre** : Effects est une bibliothèque vidéo dans Montage vidéo, tandis que Skills reste dans Texte & audio. Voir [la correction et la nouvelle maquette](../studio-video-effects-2026-11-06/README.md). Le modèle des partitions et Skills reste applicable.

## Décision de produit

- Remplacer l’ancien onglet « Mises en scène » par « Effects » et conserver « Skills » comme onglet distinct.
- « Effects » présente les effets de texte animés déjà pris en charge dans cette surface. Leur sélection ne change pas le montage : l’utilisateur choisit une cible, prévisualise dans le lecteur partagé, puis applique explicitement.
- « Skills » reste un catalogue de propositions destinées à l’agent. Le bouton de copie conserve son action et sa consigne actuelles; chaque fiche affiche le chemin du JSON associé.
- Les propositions de l’agent sont des partitions numérotées selon leur ordre et nommées par leur libellé fourni. Le nombre vient de la demande et de la liste reçue, pas de boutons A/B/C/D.
- Après comparaison, « Garder cette partition » conserve le choix et écarte les autres. Une commande CLI permet la même opération; écarter toutes les partitions reste disponible séparément.

## Repères visuels

La maquette reprend la capture réelle du Studio (1920 × 1028), ajoute l’onglet **Effects**, sépare **Skills**, puis place les cartes de partitions au-dessus de la vraie timeline. La timeline garde ses pistes habituelles; les partitions ne prennent pas la forme de plages temporelles.

L’écran utilise des libellés de partitions fournis par l’agent (« Sobre », « Cinétique », « Contrepoint ») et montre une action de conservation du choix. Ils illustrent le contenu, sans figer le catalogue ni le nombre de partitions.

## Références de logiciels de montage

1. [Adobe Premiere Pro — Add effects](https://helpx.adobe.com/vn_vi/premiere-pro/how-to/add-effects-video-clips.html) : panneau Effects avec catégories et recherche; un effet visuel se dépose sur un clip, ses contrôles apparaissent quand on sélectionne le clip, et l’effet se retire via Delete avec annulation possible. Les transitions s’appliquent à une coupe et leur durée se règle dans la timeline.
2. [CapCut — How to blur videos](https://www.capcut.com/resource/how-to-blur-videos-in-capcut) : choix dans Effects, effet glissé sur une piste dédiée, plage ajustée par ses bords et intensité réglée dans le panneau latéral.

Adaptation au Studio : garder une cible et un panneau de réglages explicites; séparer la découverte de l’effet de l’application; rendre prévisualisation, application et retrait distincts. Cette surface ne prétend pas exposer les effets vidéo génériques de CapCut : son catalogue local est limité aux effets de texte animés disponibles dans le moteur actuel.

## Preuve de départ

- Capture réelle du build avant modification : `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/342a0d32f1eb09682b136c1ecaf233bcd06741b004f8123afebaf79faa7eaf32.png`
- SHA-256 : `8f9894c02c7f2bc641545b595eaf763daa4f54c9f479661fb979ea29201069fa`
- Fichier générateur de la maquette : [`render_mockup.py`](./render_mockup.py)
- Image : [`effects-partitions-wide-1920x1028.png`](./effects-partitions-wide-1920x1028.png)

## Vérification après implémentation

Le bundle diagnostique final `b5605b7713c015ddf8053ca541177f6ea48ac4f2d642148c2db1a824176f07ec` (SHA-256 binaire `8592d37f9aa5b0453cc380ec3a766ac89b6c9498e09e9f1325473016fd50033e`) compile sans erreur. Les premières captures ont révélé un chevauchement du dernier état de carte : [avant correction, large](./postbuild-wide/editing-studio-text-audio.png). La hauteur du bandeau a été corrigée, puis le même contrôle a été relancé sur le bundle final. Les captures finales confirment l’onglet **Effects**, sa séparation de **Skills**, les cartes de partitions au-dessus de la timeline, les commandes de conservation/application et l’absence de chevauchement : [large, 1920 × 1028](./postbuild-final-wide/editing-studio-text-audio.png) · [compacte, 980 × 780](./postbuild-final-compact/editing-studio-text-audio-compact.png). Les manifestes enregistrent les empreintes et le profil isolé utilisé : [large](./postbuild-final-wide/snapshots.json) · [compact](./postbuild-final-compact/snapshots.json).

Ces captures sont des diagnostics à données synthétiques : elles montrent trois partitions dont les rendus sont respectivement en attente, en cours et en échec; aucun rendu n’était terminé. Elles ne valident pas les clics, les actions de l’agent, un projet utilisateur, la lecture d’un MP4 ou le paquet Release. Le nettoyage physique des aperçus rejetés reste conditionné à la vérification du reçu terminal.
