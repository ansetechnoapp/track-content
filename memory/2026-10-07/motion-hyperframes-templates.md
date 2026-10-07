# Migration du workspace Motion vers HyperFrames

## Demande et structure

Le 7 octobre 2026, l’utilisateur a demandé de convertir progressivement les compositions Remotion vers HyperFrames et de supprimer chaque élément Remotion uniquement après réussite du port. Pour Motion Template, les données et props, le markup HTML, les styles Tailwind/CSS, les animations CSS/GSAP et les helpers temporels déterministes sont séparés dans `app/domain/motion-hyperframes/`.

## Résolution

Le workspace principal Motion utilise maintenant l’aperçu et le rendu HyperFrames. Les 123 recettes (121 classiques et deux chaînes multi-outils) partagent toujours le catalogue. Le code est réparti dans `types.ts`, `timing.ts`, `markup.ts`, `styles.ts`, `animation.ts` et `component.ts`; la feuille Tailwind compilée provient de `pnpm run hyperframes:motion-css`.

Les anciens brouillons du champ `templateVideo` sont relus si aucun brouillon HyperFrames n’existe; les sauvegardes récentes ciblent `hyperframesTemplateVideo`. Après le basculement, `motion-remotion-preview.tsx`, `TemplateVideoComposition.tsx`, son enregistrement dans `remotion/Root.tsx`, le chemin de rendu `renderVisualStoryRequest` et `/api/motion/render` ont été supprimés. Les runners Remotion partagés et leurs dépendances restent nécessaires à d’autres outils.

## Incidents corrigés

- Le navigateur Chrome Headless Shell du cache Puppeteer échouait sur `icudtl.dat`. Un probe de lancement a permis de choisir le binaire livré avec HyperFrames, qui fonctionne.
- La composition HTML avait une hauteur nulle sans l’équivalent de `AbsoluteFill`; le remplissage plein cadre a été ajouté.
- Une règle globale `display:block` écrasait Tailwind `flex`; elle a été restreinte aux images et le placeholder est explicitement centré.
- `.motion-layout` combinait `position:absolute` et Tailwind `relative`, supprimant la hauteur des enfants; la classe conflictuelle a été retirée.
- La sérialisation GSAP contenait des littéraux de gabarit imbriqués non échappés; les backticks et interpolations internes sont maintenant échappés.

## Validation

- Typecheck, génération CSS Tailwind, vérifications HyperFrames et suites ciblées exécutés; les tests Motion passent à 20/20 et le contrat de migration à 2/2.
- Contrôle HyperFrames : 0 erreur runtime, 0 erreur Motion, 0 anomalie de layout sur 9 échantillons et contraste AA 15/15. Deux avertissements de densité persistent (310 lignes et 10 éléments sur une piste).
- Comparaison des rendus à 5 s, 1080 × 1920, 30 i/s et 150 images : SSIM global **0,980914**, intervalle par image **0,972580–0,984129**. Il s’agit d’une seule recette synthétique sans média. Le rendu HyperFrames omet le petit pictogramme situé en bas à gauche dans Remotion; de légères différences de rastérisation restent visibles.

## Ce qui reste à vérifier

La comparaison des recettes restantes et des médias réels n’est pas faite; l’aperçu interactif n’a pas été contrôlé manuellement. Le précontrôle bloque un storyboard sans les 10 images exigées pour une durée de cinq secondes. D’autres compositions Remotion restent actives, donc la dépendance partagée et les runners génériques ne peuvent pas encore être supprimés.
