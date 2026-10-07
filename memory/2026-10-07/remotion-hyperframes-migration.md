# Migration progressive de Remotion vers HyperFrames

## Objectif

Le 7 octobre 2026, l’utilisateur a demandé de convertir progressivement les productions Remotion vers HyperFrames, puis de retirer chaque élément Remotion seulement après réussite de la conversion correspondante. La règle de structure est stricte : données/props, markup HTML, styles Tailwind/CSS et animations CSS/GSAP séparés dans des modules `.ts`, avec des helpers de timing déterministes.

## État du dépôt observé

Le dépôt contient plusieurs compositions indépendantes et des runners/services Remotion partagés. L’inventaire initial a trouvé 26 fichiers dans `remotion/`, dont 19 `.tsx`. Le contrôle HyperFrames initial a repéré des usages non seekables dans `CodexTrainingComposition.tsx` et `MotionSequenceComposition.tsx`. Ces compositions n’appartiennent pas au lot Motion Template.

## Conversion Motion Template

Le workspace Motion principal de `/tools` utilise maintenant HyperFrames. La composition est répartie sous `app/domain/motion-hyperframes/` : `types.ts` pour les données, `timing.ts` pour le planning déterministe, `markup.ts` pour le HTML, `styles.ts` pour les styles et `animation.ts` pour la timeline GSAP seekable. `component.ts` assemble la composition. Le CSS Tailwind est généré par `pnpm run hyperframes:motion-css`.

Les anciens brouillons persistés sous `templateVideo` restent lisibles par repli; les nouvelles modifications sont enregistrées dans `hyperframesTemplateVideo`. Après le basculement du workspace, ont été retirés `app/components/motion-remotion-preview.tsx`, `remotion/TemplateVideoComposition.tsx`, l’enregistrement `TemplateVideo` de `remotion/Root.tsx`, le chemin `renderVisualStoryRequest` et `app/api/motion/render/route.ts`. Les services Remotion génériques et le reste de `remotion/` sont conservés, car d’autres modules en dépendent encore.

## Validation et preuve visuelle

- La comparaison la plus récente utilise les mêmes paramètres pour les deux rendus : 5 s, 1080 × 1920, 30 i/s et 150 images. FFmpeg mesure un SSIM global de **0,980914**; le SSIM par image va de **0,972580** à **0,984129**.
- Cette comparaison porte sur une seule recette synthétique sans média. Les captures à 2,5 s sont presque identiques; le rendu HyperFrames ne comporte pas le petit pictogramme visible en bas à gauche dans Remotion, et la rastérisation diffère légèrement.
- HyperFrames 0.8.41 a signalé 0 erreur runtime, 0 erreur Motion, 0 défaut de layout sur 9 échantillons et un contraste AA de 15/15. Deux avertissements de densité restent présents (310 lignes et 10 éléments temporisés sur une piste).
- `pnpm run typecheck` passe après les corrections de `toolId` et du type de pipeline. Les suites ciblées `tests/motion-hyperframes.test.ts` et `tests/motion-visual-story.test.ts` passent à 20/20; le test de contrat passe à 2/2.
- Un premier rendu a échoué parce que le Chrome Headless Shell d’un cache Puppeteer ne trouvait pas ses données ICU. Le probe a permis d’identifier et d’utiliser le Chrome Headless Shell HyperFrames fonctionnel. Le rendu complet a ensuite produit 150 images.

Les mesures antérieures SSIM 0,977826 correspondent au premier rendu de comparaison; elles sont remplacées par la mesure plus récente de 0,980914.

## Ports complémentaires et retrait des sources converties

Le 7 octobre 2026, les composants Dynamic Text, Quiz Video et Motion Sequences ont également reçu des générateurs HyperFrames modulaires dans `app/domain/dynamic-text-hyperframes/`, `app/domain/quiz-video-hyperframes/` et `app/domain/motion-sequence-hyperframes/`. Les runners Desktop correspondants utilisent le service de rendu HyperFrames et les chemins de données Desktop canoniques. Les anciennes routes de rendu Dynamic Text et Quiz Video ont été remplacées par `/api/hyperframes/...`; les anciennes sources `DynamicTextComposition.tsx`, `QuizVideoComposition.tsx` et `MotionSequenceComposition.tsx` ont été retirées. Après la suppression du dernier enregistrement, le bootstrap partagé `remotion/Root.tsx` et `remotion/index.ts` ont aussi été supprimés. Les sources Template Video avaient déjà été retirées.

Le service média encore requis par Motion a été extrait dans `tools/motion-media-service.mjs` avant la suppression de `tools/remotion-render-service.mjs`. Les libellés Desktop, les identifiants de workspace et la documentation active de ces modules désignent maintenant HyperFrames.

Le 7 octobre, Vectorization Test, Vectorize et Mocap Stickman ont aussi été portés. Vectorization Test et Vectorize séparent données, markup, styles et timeline GSAP sous `app/domain/vectorization-hyperframes/`; les anciens composants et entrées Vectorize ont été supprimés. Mocap Stickman utilise `app/domain/mocap-stickman-hyperframes/` pour les props/données, le calcul des poses, le SVG, le template HTML/CSS et la timeline. Son runner prépare les 150 images, rend avec HyperFrames, puis valide MP4, FFprobe, décodage et les neuf images de contrôle. Les sources supprimées sont `MocapStickmanComposition.tsx`, `mocap-stickman-index.tsx`, `StickmanCharacter.tsx` et l’ancien JSON de `remotion/data/`. Le composant `remotion/stickman-template.ts` reste utilisé par Stickman Demo.

Le contrôle visuel Mocap compare 5 s, 1080 × 1920, 30 i/s et 150 images : SSIM final **0,935065** après inspection et correction du badge, de la palette des membres et du placement de la carte. Le contrôle HyperFrames a signalé puis résolu l’absence de déclarations locales pour quatre polices système héritées du CSS Tailwind. Les neuf poses sont générées, et `tests/mocap-hyperframes-contract.test.mjs` passe à 3/3. Une tentative initiale avait un SSIM de 0,912550; elle a révélé que le SVG utilisait à tort le bleu du décor pour les membres éloignés et que les textes de l’interface n’étaient pas rendus comme dans la source. Après la correction de palette et le retour des textes/cartes en HTML/CSS, la mesure est montée à 0,935065.

Les dépendances et le runtime Remotion restent actifs pour Codex Training, Overlay Illustrations et Stickman Demo; ils ne peuvent pas être retirés avant ces conversions.

## Audit et validation de cette passe

- `node --test --experimental-strip-types` sur les contrats Motion, le runner séquences, Dynamic Text, Quiz et les routes de production : **48/48**.
- `pnpm run typecheck` avait réussi pendant les ports précédents. Lors du présent audit, il échoue sur des champs `ownerGeneration` manquants dans `app/components/unified-studio-shell.tsx` et `tests/desktop-lifecycle.test.ts`; ces erreurs ne sont pas dans les modules HyperFrames convertis.
- `pnpm run hyperframes:motion-css` et les contrôles de syntaxe ont déjà réussi pendant cette migration.
- Le premier lancement du smoke WebM a échoué dans son harnais avant d’observer le bail : le test renseignait `TRACK_CONTENT_RESOURCE_SCHEDULER_DIR`, alors que `resource-scheduler.mjs` lit `TRACK_RESOURCE_SCHEDULER_DIR`. Le nom a été corrigé.
- Les rendus smoke suivants ont révélé puis corrigé trois défauts du port Canvas : le scanner WCAG ne peut pas lire du texte dessiné dans canvas (option de contraste DOM désactivée explicitement), quatre fontes système du CSS Tailwind n’avaient pas de déclarations locales, et les attributs HyperFrames (`data-composition-id`, dimensions, durée, fps) étaient sur `<main>` plutôt que sur `#root`. Le wrapper possède maintenant les métadonnées du contrat et l’élément de scène un id stable pour Studio.
- Le smoke complet WebM/FFprobe/annulation Motion Sequence a ensuite réussi après correction de l’import `copyFile` et de la validation VP9 attendue par HyperFrames 0.8.41; le test `tests/motion-sequence-render-runtime-smoke.mjs` a passé le rendu, le contrôle FFprobe, l’annulation/nettoyage et la libération du bail.
- La comparaison SSIM de 0,980914 porte toujours uniquement sur une recette Motion synthétique. L’équivalence visuelle de Dynamic Text, Quiz et Motion Sequences n’est pas confirmée par une comparaison de rendus dans cette passe.

## Limites restantes

La preuve visuelle Motion reste limitée à une recette synthétique sans média, et les comparaisons dédiées Dynamic Text, Quiz, Motion Sequences, Vectorization Test et Vectorize restent à faire. Le SSIM Mocap est inférieur à la comparaison Motion; la capture de référence Remotion a été rendue à demi-échelle puis agrandie, et la différence de rastérisation subsiste malgré l’inspection des poses. Codex Training, Overlay Illustrations et Stickman Demo restent sous Remotion; leurs sources et dépendances partagées doivent être conservées.
