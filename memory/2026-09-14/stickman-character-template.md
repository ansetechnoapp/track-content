# Template de personnage stickman réutilisable — 2026-09-14

## Contexte

Après validation du mouvement mocap de cinq secondes, les huit images de référence fournies par l’utilisateur ont servi à définir l’identité visuelle du stickman du projet. La production reste gratuite et la surface utilisée est `/tools`.

## Symptôme observé

Le rig mocap produisait un mouvement crédible, mais son personnage de démonstration n’avait pas encore une identité propre ni un contrat graphique réutilisable pour les prochaines scènes.

## Cause confirmée

Le mouvement et l’apparence étaient couplés dans la composition : changer la silhouette, l’expression ou l’accessoire obligeait à modifier la scène au lieu de réutiliser le même rig.

## Résolution

- Création de `remotion/StickmanCharacter.tsx`, un composant SVG original avec silhouette noire arrondie, tête ronde crème, cheveux, yeux, sourcils, bouche, mains simplifiées, pieds ovales et profondeur avant/arrière.
- Création de `remotion/stickman-template.ts` avec trois presets sérialisables : `signature` avec foulard jaune, `ink` sans accessoire et `business` avec cravate rouge.
- Intégration du composant dans `remotion/MocapStickmanComposition.tsx` sans modifier les données de capture, la cinématique avant ou les neuf points de contrôle.
- Ajout de la page `/tools/stickman-template` avec lecteur MP4, téléchargement du test et du manifeste, choix de preset, prompt de cohérence copiable et image de référence visible dans l’interface.
- Le renderer accepte `--preset=signature|ink|business`, ce qui permet de réutiliser le même mouvement avec une identité graphique différente.

## Prévention

- Conserver les proportions, l’épaisseur des membres, les expressions et l’accessoire choisis pendant toute une scène.
- Ne jamais régénérer librement le personnage entre deux images : toutes les poses doivent passer par le même composant et le même preset.
- Tester d’abord cinq secondes et neuf poses visibles avant de produire une minute complète ; la règle de production reste 120 images pour 60 secondes.
- Garder le prompt et le manifeste accessibles depuis `/tools`, afin que l’utilisateur ne dépende pas d’un fichier local caché.

## Validation

- MP4 personnalisé `public/demos/stickman-mocap-5s.mp4` : H.264, 1080×1920, 30 fps, 5 secondes, neuf poses.
- `pnpm exec tsc --noEmit --pretty false` réussi.
- ESLint ciblé réussi sur le composant, la composition, les pages et le renderer.
- `pnpm run build` réussi ; les routes `/tools/stickman-mocap` et `/tools/stickman-template` sont incluses.
- Contrôle navigateur de `/tools/stickman-template` réussi : page visible, MP4 prêt (`readyState=4`, 5 s, 1080×1920), trois presets présents, sélection `Mini-business` répercutée dans l’interface, aucune erreur déclarée.

## Limites / risques

La vidéo actuellement publiée est le preset `signature` ; le choix d’un autre preset dans l’interface met à jour le contrat de scène, mais ne lance pas encore un rendu serveur automatique. Le rendu d’une variante se fait par le script avec son option `--preset`. Le personnage est un dessin vectoriel 2D original inspiré des caractéristiques communes des références, pas une copie pixel par pixel d’une image externe.
