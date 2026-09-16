# HyperFrames local render

## Contexte

Le 16 septembre 2026, HyperFrames by HeyGen a été évalué dans `work/hyperframes-lab` pour déterminer comment l’utiliser dans Track Content avec un budget nul. La version CLI testée est `0.8.41`.

## Symptôme observé

Le scaffold `hyperframes init` crée correctement une composition portrait, mais lance ensuite son propre installateur `npx` pour les compétences. Le premier Chrome headless du cache échouait avec `Invalid file descriptor to ICU data`. Après réparation du cache, `check` passait avec le chemin explicite du nouveau Chrome Headless Shell. Le rendu MP4 direct atteignait la phase d’encodage puis échouait car l’FFmpeg système ne contient pas `libx264` et rejette `x264-params`.

## Cause confirmée

La validation HTML/Chrome n’était pas en cause : `check` a validé le lint, le runtime, neuf échantillons de layout, la motion et le contraste. Le blocage MP4 vient exclusivement de l’encodeur FFmpeg disponible. Le format WebM HyperFrames, lui, a été encodé correctement.

## Résolution

- Utiliser `pnpm dlx hyperframes@0.8.41` au lieu de `npx`/`npm`.
- Forcer `HYPERFRAMES_BROWSER_PATH` vers Chrome Headless Shell 152 fonctionnel.
- Désactiver la télémétrie avec `HYPERFRAMES_NO_TELEMETRY=1`.
- Rendre en WebM avec HyperFrames, puis convertir localement en MP4 avec `libopenh264`.
- Conserver le bac à sable et sa procédure dans `work/hyperframes-lab`.

## Prévention

Toujours exécuter `doctor`, puis `check`, avant le rendu. Ne jamais appeler les chemins `auth`, cloud, publish ou AWS dans ce projet. Ne pas réintroduire `npx` dans les scripts. Pour un MP4 natif HyperFrames, installer uniquement un FFmpeg gratuit disposant d’un encodeur accepté après validation ; sinon conserver la conversion WebM → H.264 documentée.

## Validation

`check` est passé. Un WebM de 10 secondes, 1080×1920, 30 fps a été rendu localement en 4 min 1 s. La conversion `libopenh264` a produit un MP4 lisible de 10 secondes, 1080×1920, 30 fps. Une image à 5 secondes a été contrôlée visuellement.

## Limites / risques

Le rendu CPU est lent sur cette machine et la conversion finale reste une étape FFmpeg distincte. Les compétences officielles du dépôt recommandent `npx`, mais cette recommandation est remplacée ici par la règle locale `pnpm`/`bun`. La surface `/tools` expose maintenant le prototype, les téléchargements MP4/WebM et les commandes copiables ; elle ne lance pas encore un rendu depuis l’interface.

## Audit senior et corrections

L’audit du 16 septembre 2026 a trouvé puis corrigé trois défauts :

- la timeline JavaScript minimale ne respectait pas le contrat HyperFrames ; elle a été remplacée par une timeline GSAP finie et seekable ;
- GSAP était chargé depuis jsDelivr ; la version `3.14.2` est maintenant déclarée par `pnpm` et copiée dans `vendor/gsap.min.js` ;
- le chemin Chrome absolu et le script `publish` rendaient le laboratoire fragile ou incompatible avec le budget nul ; les commandes utilisent maintenant `browser ensure`, et la voie `publish` a été supprimée.

Le bouton de copie de l’interface gère aussi les refus du presse-papiers. Après correction : `hyperframes check` passe avec 0 erreur et 0 avertissement, le rendu WebM 10 secondes / 1080×1920 / 30 fps fonctionne, la conversion MP4 `libopenh264` passe, puis `pnpm typecheck`, ESLint ciblé et `pnpm build` passent.

Le compilateur HyperFrames peut encore annoncer une police Inter mise en cache dans son propre pipeline malgré la pile système déclarée dans la composition ; aucun CDN n’est référencé par `index.html`, et aucun rendu cloud, compte ou clé API n’est utilisé.

## Rendu dynamique depuis `/tools`

Le 16 septembre 2026, le panneau HyperFrames a été relié à trois routes locales : création asynchrone du rendu, polling du statut et téléchargement protégé du MP4/WebM. Le service utilise uniquement la composition fixe du laboratoire, valide la composition avant rendu, limite à un job simultané, rend en WebM puis convertit en MP4 avec `libopenh264`, et enregistre l’artefact dans le projet Studio.

Le premier test du service a révélé `spawn EINVAL` sous Windows avec `pnpm.cmd` lancé sans shell ; le lanceur contrôlé utilise maintenant le mode shell uniquement pour ce binaire fixe. Les écritures de progression sont sérialisées pour éviter qu’un ancien événement ne remplace l’état final. Test réel validé : job créé, 300 frames, polling, conversion et URLs de téléchargement terminées avec succès.

## Audit senior complémentaire

L’audit complémentaire a corrigé deux faiblesses : chaque job et chaque fichier généré sont maintenant liés à `ownerId`, et les routes de statut/téléchargement refusent un autre utilisateur même avec un identifiant de job valide ; la création vérifie aussi que le `projectId` appartient à l’utilisateur connecté. Le téléchargement passe par un flux de fichier au lieu de charger toute la vidéo en mémoire.

HyperFrames peut maintenant être ouvert avec un projet Studio sans liaison CapCut, car le rendu HTML local n’en dépend pas ; les autres outils CapCut gardent leur obligation de liaison. Contrat ajouté pour l’isolation, le polling, le rendu local et les routes : 6/6 tests ciblés. Typecheck, ESLint ciblé et build final validés.
