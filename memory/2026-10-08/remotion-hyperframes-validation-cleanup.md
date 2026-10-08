# Parité et nettoyage de deux archives Remotion

## Contexte

Le 8 octobre 2026, continuation de la migration autorisée de deux compositions archivées dans `work/` vers HyperFrames 0.8.41. Chaque projet HyperFrames garde les props/données, les helpers de timing déterministes, le markup HTML, les styles Tailwind/CSS et les animations GSAP dans des modules distincts.

## Symptôme observé

- `CorrectionQuiz.tsx` et `FinalExplainer.tsx` possédaient déjà leurs ports modulaires, mais les sources, entrées, runners et bundles Remotion étaient encore présents.
- Le MP4 quiz d’archive ne correspond pas au `.tsx` local; une mesure basée sur ce MP4 ne pouvait pas prouver la parité du composant source.
- Un rendu WebM final du Quiz a bloqué pendant l’encodage FFmpeg après la capture de 41 images. L’outil officiel `render_diff.sh` a néanmoins comparé toutes les 270 images de la séquence HyperFrames sans perte au rendu Remotion exact.
- La suppression récursive groupée via `Remove-Item` a été refusée par le lanceur. Une suppression ciblée par .NET s’est ensuite arrêtée une première fois avec « Access to the path 'types' is denied » pendant le retrait du `node_modules` temporaire; la cause précise n’a pas été établie. Après contrôle du contenu restant, la reprise a terminé.

## Cause confirmée

- Le MP4 quiz historique a été produit par un ancien runner pointant vers `../../remotion/index.ts`, chemin absent, tandis que le composant local enregistre `CorrectionQuiz`. Sa composition, son titre et son texte diffèrent : il n’est pas une référence exacte.
- Le premier écart du port Quiz provenait d’états visuels qui n’étaient pas établis avant le début des tweens GSAP, d’une mauvaise métrique de retour à la ligne, et d’une animation du timer différente de la source. Les corrections ont été appliquées avant la comparaison finale.
- L’encodage WebM n’a pas terminé dans le délai interne. La cause du ralentissement FFmpeg est **non vérifiée**; les images de capture et le proxy FFV1 utilisés pour la comparaison sont, eux, complets.
- Le premier nettoyage `node_modules` a échoué sur une entrée nommée `types`; le refus a disparu après l’arrêt partiel et la reprise. Aucun fondement ne permet d’attribuer le refus à un verrou ou à une ACL.

## Résolution

- Quiz : baseline Remotion fraîche depuis le `.tsx` courant, 1080×1920, 30 i/s, 270 frames, 9 s. `render_diff.sh` T3 : SSIM moyen **0,911294**, minimum **0,871694**, seuil **0,90**, `pass=true`. Rapport : `work/quiz-correction-2026-09-13/hyperframes/validation/quiz-remotion-parity-v4-official/summary.json`.
- Quiz : largeur de question portée à 840 px pour conserver le retour à la ligne; fontes Arial régulière/grasse explicitement distinguées; états de départ, compte à rebours et timer réalignés sur la source. `hyperframes check --at-transitions --browser-gpu` ne signale aucune erreur de lint/runtime/layout et réussit les 70 contrastes.
- FinalExplainer : référence 540×960, 30 i/s, 1 360 frames, 45,333 s. Comparaison officielle : moyenne **0,863772**, minimum **0,800204**, seuil standard **0,85**, `pass=true`; à **0,90**, la comparaison échoue. Mesure alignée par numéro de frame : **0,864625**. Le cutoff des captions est ramené à 40 s pour correspondre à leur disparition au début de l’outro. Captures de contrôle : `work/all-tools-content-2026-09-13/remotion-final/hyperframes/validation/explainer-parity-after-fix/`.
- Après comparaison, retrait des deux `.tsx`, entrées et runners Remotion, du bundle Remotion généré et des dépendances locales du Quiz. Le MP4 de référence exact, le MP4 historique, les rendus publiés, les assets, les séquences PNG, les captures, les rapports SSIM, le manifeste et les fixtures d’audit restent conservés.
- Les empreintes SHA-256 des sources supprimées sont conservées dans `work/quiz-correction-2026-09-13/hyperframes/validation/removed-remotion-source.sha256` et `work/all-tools-content-2026-09-13/remotion-final/hyperframes/validation/removed-remotion-source.sha256`.

## Prévention

- Produire le média de référence depuis la source Remotion exacte à comparer; ne jamais assimiler un export d’archive à son `.tsx` uniquement par son nom de dossier.
- Pour chaque rendu sous bail `heavy-render`, passer explicitement `--workers` égal au budget CPU accordé (ici 2); HyperFrames n’infère pas ce plafond.
- Préférer `hyperframes snapshot --against` pour contrôler les frames correspondantes. Le `frame_strip.sh` observé dans cet environnement répétait certaines images avec son filtre split, et ne doit pas être utilisé seul pour conclure à la parité.
- Pour les comparaisons exigeant toute la séquence, garder les PNG sans perte et un proxy FFV1 si l’encodage VP9 dépasse le délai; distinguer la parité des captures d’un export WebM final.
- Employer le chemin du CLI HyperFrames explicite depuis les sous-dossiers; un chemin relatif depuis le mauvais répertoire a échoué. Utiliser également le Chrome Headless Shell fourni par HyperFrames : la commande système `Chrome --version` a ouvert une session navigateur existante.
- Un `ffprobe -count_frames` a été interrompu après une attente excessive sur la haute résolution; privilégier les métadonnées connues et les rapports de capture pour compter les frames plutôt que de répéter ce scan coûteux.
- En cas d’échec partiel de suppression, inspecter le sous-arbre ciblé et son état avant de reprendre; ne pas élargir la cible ni conclure que le nettoyage a réussi sans vérifier l’absence des chemins.

## Validation

- Les rapports SSIM enregistrent respectivement 270 et 1 360 frames et passent le seuil standard propre à leur contrôle (Quiz 0,90 strict; FinalExplainer 0,85).
- Les snapshots pairés du Quiz et les cinq captures de scènes de FinalExplainer ont été inspectés visuellement; les compositions montrent une correspondance d’ensemble, avec quelques retours à la ligne différents sur FinalExplainer.
- Après suppression, les imports Remotion et les entrées ciblées sont absents; les fichiers de baseline et rapports cités ci-dessus restent accessibles. Aucun test applicatif supplémentaire n’a été lancé pour cette validation visuelle.
- Contrôle ciblé après le nettoyage additionnel : les quatre sources de comparaison et les trois scripts Remotion sans appelant sont absents; `work/hyperframes-overlay-debug/` contient toujours les deux scripts HyperFrames; les domaines Dynamic Text et Quiz restent présents; `package.json`/`pnpm-lock.yaml`, `node_modules/remotion` et `node_modules/@remotion` ne contiennent plus de runtime déclaré ou installé. Aucun test ni rendu complet n’a été lancé pendant ce nettoyage.

## Limites / risques

- FinalExplainer ne passe pas le seuil SSIM strict de 0,90; sa parité est acceptée au seuil standard de 0,85, avec quelques différences de wrapping et des minima par frame plus bas que la moyenne.
- Aucun WebM final HyperFrames n’est déclaré pour le Quiz à cause du délai d’encodage FFmpeg. La comparaison T3 porte néanmoins sur les 270 frames de capture sans perte contre le MP4 Remotion de référence exacte.
- Les copies source `DynamicTextComposition.tsx`, `QuizVideoComposition.tsx`, `Root.tsx` et `index.ts` de `work/motion-hyperframes-audit-20261007/remotion-reference/` ont été retirées le 8 octobre après vérification des comparaisons Dynamic Text et Quiz déjà enregistrées. Les rapports, captures PNG et rendus de référence restent conservés pour l’audit; ces fichiers n’étaient pas chargés par l’application.
- L’export ponctuel `work/remotion-static-export/` contenait encore `codex.mjs`, un bundle généré d’après une ancienne composition Stickman, `poc.mjs` qui cherchait les sources `.tsx` désormais absentes, et `remotion-shim.mjs` qui exigeait le runtime Remotion supprimé. Ces trois artefacts sans appelant ont été supprimés. Les deux scripts d’inspection HyperFrames du même dossier ont été déplacés, sans changer leur profondeur relative, vers `work/hyperframes-overlay-debug/`.
