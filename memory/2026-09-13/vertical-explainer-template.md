# Template explainer vertical modulaire — 2026-09-13

## Contexte

Le projet devait transformer le gestionnaire de templates de `/tools` en template réutilisable pour des contenus éducatifs verticaux, à partir d’images fournies par l’utilisateur et sans dépendre d’un système de génération de consignes visuelles.

## Symptôme observé

Le catalogue Motion contenait déjà des recettes 9:16, l’import manuel d’images, le mode `provided-images`, la prévisualisation Remotion et le rendu MP4 local, mais aucune recette dédiée ne réunissait une progression pédagogique stable et la chaîne d’outils vidéo demandée.

## Cause confirmée

Le modèle `MotionTemplateDefinition` ne portait pas de description sérialisable de la chaîne de production. La composition Remotion ne possédait pas non plus de mise en page spécifique pour une explication structurée en accroche, mécanisme, exemple et conclusion.

## Résolution

- Ajout du template `explainer-vertical-modular` dans le catalogue `/tools`.
- Le template choisit par défaut `provided-images`, conserve les médias lors d’un changement de recette et répartit la durée entre les images fournies.
- Ajout d’une chaîne sérialisable de 14 outils : GIMP, Krita, Inkscape, ImageMagick, Blender, Manim, Motion Canvas, Whisper.cpp, Audacity, FFsubsync, Subtitle Edit, Remotion, FFmpeg et FFprobe.
- Ajout d’une carte de chaîne visible dans l’éditeur, sans champ de génération de consignes visuelles pour cette recette.
- Ajout d’un rendu Remotion spécifique avec phases `QUESTION`, `MÉCANISME`, `EXEMPLE` et `CONCLUSION`, image principale, images avant/actuelle/après et progression visuelle.
- Le manifeste exporté contient la chaîne de production afin de conserver les outils, leurs rôles et leurs sorties avec le projet.
- La famille `multi-tool-pipeline` sépare maintenant ce template des recettes Motion classiques dans le catalogue `/tools`. Quand toutes les familles sont affichées, l’interface rend deux collections distinctes ; le filtre `Chaîne multi-outils` permet de n’afficher que ces recettes spécialisées.

## Prévention

- Les images, leurs métadonnées et les sorties restent isolées par `projectId` ; Redux ne conserve pas les octets de fichiers.
- Le rendu local reste Remotion puis FFmpeg/FFprobe ; CapCut reste l’éditeur final du projet.
- Blender et Manim sont des modules spécialisés activés lorsque le contenu comporte respectivement une scène 3D ou une explication mathématique ; ils ne doivent pas fabriquer artificiellement du contenu absent.
- Toute nouvelle recette doit rester sérialisable, réutilisable avec des images fournies et visible depuis `/tools`.
- Les templates qui coordonnent plusieurs outils doivent être affectés à `multi-tool-pipeline` afin de rester lisibles et séparés des recettes centrées uniquement sur Motion.

## Validation

- `pnpm run typecheck` : réussi.
- ESLint ciblé sur le catalogue, l’éditeur, la composition et le test : réussi.
- Tests Motion ciblés : 12/12 réussis.
- `pnpm run build` : réussi.
- La séparation navigateur des collections `Chaînes multi-outils` et `Templates Motion classiques` est couverte par le contrat d’interface et le test du catalogue.
- Suite complète : 280/282 réussis ; les deux échecs restants sont les intégrations CapCut qui refusent normalement l’écriture lorsque CapCut est ouvert.

## Limites / risques

La carte de chaîne décrit et sérialise les étapes imposées ; les outils d’auteur d’images et les modules spécialisés fournissent leurs fichiers au template lorsqu’ils sont utilisés. Le test navigateur de l’éditeur complet nécessite un projet Studio lié à un brouillon CapCut, qui n’a pas été créé automatiquement.
