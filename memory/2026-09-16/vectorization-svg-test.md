# Test complet de vectorisation SVG (VTracer → Inkscape → SVGO → animation)

## Contexte

Le 16 septembre 2026, le test complet de vectorisation demandé avant la création de `/tools?tool=vectorize` a été réalisé dans `work/vectorization-test/` sur une seule image : vectoriser (VTracer), regrouper (équivalent automatisé du nettoyage Inkscape), optimiser (SVGO), animer 5 s (Remotion), rendre en 540×960 puis exporter 1080×1920, et contrôler avec FFprobe.

Aucune image plate n'existait dans le projet (toutes les images candidates mesuraient 18 000 à 50 000 couleurs réduites, photo-réalistes). Une illustration originale 1080×1920 à 14 couleurs plates (personnage, téléphone, décor) a donc été créée par script, avec des groupes d'animation prévus dès la conception.

## Faits observés

- VTracer 0.6.15 : 27 chemins / 2 485 points / ~35 Ko en 1,3 s (image plate).
- `cleaned.svg` : 24 groupes nommés (`background*`, `character-*`, `character-head-group` imbriqué, `prop-phone*`), rendu Inkscape identique à traced (écart 0,01 %), écart vs original 0,35 %.
- `optimized.svg` : 21,7 Ko après SVGO, 27 ids de chemins + 24 groupes conservés, rendu pixel-identique à cleaned.
- Animation : composition `VectorizationTest5s` (Remotion, 150 frames, 30 fps) pilotée par ids ; rendu 540×960 en 12,6 s ; MP4 final 1080×1920 / 30 fps / 5,000 s / 1,7 Mo, décodage sans erreur.
- Vérifications par région : tête 8,3 %, yeux 19,3 %, bras 12,3 %, global 7,5 % de pixels différents entre instants — l'animation est réelle, pas un statique.
- Artefacts publiés dans `public/demos/vectorization-test/` (SVG, MP4 1080p et 540p, image source, comparaison, rapport, 9 images de référence) conformément à la règle d'interface du projet.

## Causes confirmées (incidents et pièges)

1. **Segfault vtracer sous Python 3.14** : tout appel à `convert_image_to_svg_py` avec arguments nommés provoque un crash (bug ABI PyO3). L'appel positionnel des 13 paramètres (ordre de `vtracer.pyi`) fonctionne parfaitement.
2. **Fusion des formes de même couleur** : VTracer fusionne les formes adjacentes de même remplissage (bras collés au torse, mains dans la tête). L'image source doit dissocier les formes (écart de 8 px) et les couleurs dupliquées doivent être classées par position, pas par couleur.
3. **Entrelacement des couleurs par VTracer** : l'ordre du document entrelace les remplissages (un fragment de ciel entre les jambes vient après le sol). Regrouper par couleur réordonne les chemins et casse l'empilement. Réparation automatique appliquée : chaque chemin cassant l'ordre est réaffecté au groupe d'un voisin chevauchant jusqu'à séquence identique.
4. **Imbrication d'un groupe et ordre de peinture** : hisser les parties de tête à la première occurrence repeignait la tête avant le téléphone. Placer le groupe imbriqué à la position du **dernier** de ses membres préserve le rendu (aucun chevauchement tête/téléphone).
5. **SVGO 4.x** : le chargement d'un fichier de config échoue (résolution contre la racine du projet). Utiliser l'API Node `svgo.optimize()` avec `cleanupIds`, `collapseGroups`, `mergePaths` et `moveGroupAttrsToElems` désactivés pour garder le contrat d'animation.

## Résolution appliquée

Chaîne automatisée reproductible dans `work/vectorization-test/` : `make_test_image.py` → `vectorize_test.py` (appel positionnel) → `group_test.py` (regroupement + réparation d'ordre + validations rendu) → `svgo.optimize()` (Node) → `build_svg_module.py` (module TS typé depuis le SVG) → `remotion/VectorizationTestComposition.tsx` + `vectorization-test-animation.ts` → `tools/render-vectorization-test.mjs` (bundle, rendu, upscale libopenh264, FFprobe, rapport). Le rendu suit le pattern `render-mocap-stickman.mjs` (rendu 540×960 puis upscale 1080×1920, encodeur détecté automatiquement).

## Prévention à conserver

- Toujours appeler VTracer **par position** dans ce venv (jamais d'arguments nommés) ; documenter l'ordre dans tout service `/tools?tool=vectorize`.
- Après tout regroupement, **revérifier l'ordre de peinture** par rendu Inkscape + diff pixels ; le groupe imbriqué se place au dernier membre.
- SVGO : désactiver explicitement les plugins qui touchent aux ids/groupes ; revérifier les ids après optimisation.
- Pour `/tools` : n'accepter d'abord que des illustrations plates (peu de couleurs) ; une photo produit des centaines de chemins et un SVG difficilement animable.
- La tête, les bras et tout sous-ensemble mobile doivent être **des formes disjointes dans l'image source** — cette contrainte doit être indiquée à la génération d'images.

## Validation réalisée

- `pnpm typecheck` : aucune erreur.
- ESLint ciblé sur les 5 fichiers remotion, le test et le script de rendu : aucune erreur.
- Test contrat `tests/vectorization-test-contract.test.mjs` : 4/4 (groupes/ids, composition, script de rendu, artefacts publiés).
- Contrôles média : FFprobe (1080×1920, 30 fps, 5,000 s, h264, yuvj420p), décodage complet sans erreur, diffs par région positives.
- Artefacts accessibles depuis `public/demos/vectorization-test/` (règle d'interface : image, SVG, MP4, rapport et 9 poses téléchargeables).

## Limites / risques

- Le rendu Remotion reste CPU (~12,6 s pour 150 frames en 540p ; l'upscale 1080p est négligeable). Une minute d'animation (~1 800 frames) demanderait ~2,5 min de calcul à quality égale.
- Le suivi du téléphone est une approximation géométrique de la main ; pour des poses complexes, il faudra animer téléphone + main dans un même groupe.
- `pix_fmt` sorti en `yuvj420p` (full range) après upscale ; lisible partout mais à surveiller si un jour un pipeline broadcast est visé.
