# Prototype stickman productivité V2 — 2026-09-14

## Contexte

Retour utilisateur sur la V1 : le rendu ressemblait à des cartes de texte, le personnage était trop petit et les mouvements étaient presque imperceptibles. Une seconde version a été produite sans dépense, en conservant le renderer Remotion/React/SVG et l’accès depuis `/tools`.

## Symptôme observé

La V1 ne démontrait pas suffisamment une animation de personnage : changements de pose faibles, déplacements limités et texte dominant la composition.

## Cause confirmée

La composition V1 utilisait surtout une scène statique par intervalle, une amplitude de déplacement faible et un personnage rendu à une échelle inférieure à l’espace disponible. Les éléments d’interface et de texte occupaient une part trop importante de l’écran.

## Résolution

- Le personnage a été agrandi et enrichi avec articulations visibles, mains, genoux et chaussures.
- Les scènes de planification et de rêve utilisent maintenant des déplacements continus dans le cadre, avec interpolation et easing.
- La course, la respiration, le saut de surprise et le mouvement de rangement ont reçu des amplitudes explicites.
- Des effets animés ont été ajoutés : lignes de vitesse, progression, respiration, Z flottants, anneau de surprise, rayons d’impact et papiers projetés.
- La carte de texte a été réduite pour laisser plus de place à l’action.
- La V1 est conservée dans `public/demos/stickman-productivite-60s.mp4`; la page web présente désormais la V2 et propose la comparaison.

## Prévention

Pour les prochaines animations, valider au moins trois intervalles de mouvement entre images, mesurer la position du personnage à plusieurs timecodes et vérifier que l’action principale occupe la majorité de la zone centrale. Séparer clairement le niveau « stickman stylisé animé » du niveau « animation naturelle de qualité studio ».

## Validation

- `pnpm exec tsc --noEmit` réussi.
- `node --check tools/render-stickman-demo.mjs` réussi.
- Huit images de contrôle V2 extraites à 0, 7, 16, 25, 34, 43, 52 et 59 secondes.
- FFprobe : MPEG-4, 1080×1920, 30 fps, durée exacte 60,000 s, sans piste audio.
- Page web HTTP 200 ; le lecteur et le téléchargement pointent vers la V2.

## Limites / risques

La V2 est nettement plus animée mais reste un stickman vectoriel stylisé, pas une animation réaliste ou une vidéo image-vers-vidéo. Pour franchir ce niveau, il faudra ajouter un vrai rig avec cinématique inverse, contacts de pieds, anticipation, suivi de mouvement, voix/sons et davantage de poses clés, tout en restant compatible avec le rendu CPU de la machine.

