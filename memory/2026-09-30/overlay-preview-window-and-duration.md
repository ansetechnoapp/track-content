# Aperçu overlay : timeline, cadence et temps de rendu

Date : 30 septembre 2026

## Contexte

Mesure d’un aperçu de 15 secondes du projet `00000005`, rendu dans un chemin temporaire sous `work/`. CapCut était fermé. Le brouillon et ses médias ont été lus, sans écriture dans le projet CapCut.

## Faits observés

- Première commande : `pnpm run video:overlay-preview -- --project 00000005 --limit 15 --out work/overlay-preview-benchmark-2026-09-30-sample.mp4`.
- Temps mural : 32,91 s, lancement `pnpm` compris.
- `ffprobe` a relevé 15,666667 s au conteneur et sur la vidéo, mais 14,678005 s sur l’audio. L’intervalle initial 0–0,40 s avant la première incrustation manquait également.
- Le code construisait les segments depuis les seules scènes d’incrustation et ne bornait pas le fichier final à `--limit`.
- Deux rendus répétés après la première correction ont duré 32,40 s et 32,65 s en appel direct à Node. `ffprobe` confirmait 15 s au conteneur, mais seulement 447 images et une cadence moyenne de 29,866 i/s; le concat final n’était donc pas à cadence constante.
- Deux rendus segmentés après correction de cadence ont duré 32,91 s et 31,77 s. Le code encodait les fenêtres puis réencodait la timeline complète.
- Une validation `--limit 35` après passage en une seule passe a duré 44,43 s et couvert les trois premières scènes.
- Le FFmpeg local expose `h264_qsv`; un probe a encodé une seconde en 1920 × 1080 avec succès. Trois assemblages de 15 s via QSV ont pris 15,94 s, 19,61 s et 17,96 s; deux rendus logiciels directs en une passe ont pris 18,73 s et 19,21 s.

## Cause confirmée et résolution

Le compositeur construit maintenant le graphe FFmpeg complet et encode le MP4 final une seule fois. Les sources overlay sont décalées par `setpts` aux temps absolus du manifeste; `eof_action=pass` conserve la vidéo de fond avant, entre et après leurs fenêtres. La sortie est bornée à `--limit` et à la cadence constante du manifeste. Dans l’essai, ajouter `enable` au second overlay le masquait; les horodatages et la fin naturelle du flux suffisent à garder la bonne fenêtre. Le registre expose `--out` et la limite; le guide avertit que le chemin de sortie existant est remplacé.

## Prévention

- Contrôler durée, cadence moyenne et nombre d’images par `ffprobe` après un rendu borné; ne pas se contenter de la cadence nominale.
- Vérifier visuellement une image avant et après chaque fenêtre overlay : une sortie FFmpeg correcte en métadonnées ne garantit pas que chaque illustration soit visible au bon instant.
- Choisir un chemin de sortie unique sous `work/` pour ne pas écraser un artefact de production.
- Garder les entrées variables (identifiant, limite et sortie) dans le registre agent et décrire les effets d’écrasement dans le guide.

## Validation réalisée

- Trois rendus avec le compositeur en une passe ont pris 22,04 s, 19,05 s et 18,89 s; médiane 19,05 s, environ 41 % sous la moyenne des deux rendus segmentés (32,34 s). Même source, durée demandée, format et paramètres d’encodage.
- `ffprobe` confirme les trois sorties optimisées : conteneur, vidéo et audio de 15,000 s; H.264 1920 × 1080, 450 images, cadence nominale et moyenne de 30/1; audio AAC. `vfrdet` signale 0/449 intervalle irrégulier sur une sortie.
- SSIM entre l’ancienne et la nouvelle sortie : 0,951401. Les repères visuels confirment les deux illustrations; l’ancienne sortie prolongeait la première scène d’une image au-delà de sa borne.
- Le rendu à 35 s confirme 1 050 images à 30/1, audio et vidéo de 35 s, `vfrdet` à 0/1049 et présence/fin attendues du troisième overlay.
- QSV : sortie H.264 High, 450 images à 30/1, 15 s et `vfrdet` à 0/449; SSIM face à l’OpenH264 logiciel : 0,991811. Sa médiane est d’environ 5 % sous celle des deux rendus logiciels directs (17,96 s contre 18,97 s), mais les durées se recouvrent; pas de changement du choix par défaut.
- `pnpm run scripts:doctor` réussit : 28 scripts agent, 4 raccourcis et 44 commandes cohérents.
- Aucune suite de tests n’a été exécutée. Le benchmark mesure l’assemblage overlay de `00000005`; les trois workflows complets et les gains du nouveau logiciel restent à mesurer.
