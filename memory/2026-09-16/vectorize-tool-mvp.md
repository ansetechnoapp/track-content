# MVP `/tools?tool=vectorize` — construction et validation complète

## Contexte

Le 16 septembre 2026, suite au test de vectorisation validé (voir `vectorization-svg-test.md`), le MVP de l'outil `/tools?tool=vectorize` a été construit et validé de bout en bout : une illustration plate importée depuis l'interface suit tout le parcours (SVG propre → groupes animables → comparaison → animation 5 s → 9 poses → MP4 1080×1920 → téléchargements).

## Faits observés

- **Architecture** (patterns HyperFrames réutilisés, aucune nouvelle logique de vectorisation) :
  - `tools/vectorize_pipeline.py` : chaîne Python encapsulée (analyse couleurs → filtre « illustration plate » → VTracer positionnel → regroupement en 3 couches `background`/`character`/`prop` préservant l'ordre de peinture → SVGO).
  - `tools/vectorize-service.mjs` : jobs asynchrones `queued → running → cleaning → optimizing → rendering → completed/failed`, persistance `work/vectorize-jobs/<jobId>/job.json`, cache de scan invalidé à chaque mise à jour, idempotence par (sourceId, profil), sources importées isolées sous `work/vectorize-jobs/_sources/`.
  - `tools/vectorize-render-job.mjs` : rendu Remotion en processus isolé (bundle → 150 frames 540×960 → upscale 1080×1920 → 9 poses → render.json).
  - Routes API `/api/vectorize/source` et `/api/vectorize/jobs[/[jobId][/file]]` avec authentification, vérification d'origine et d'appartenance du projet Studio.
  - RTK Query (`createVectorizeSource`, `createVectorizeJob`, `vectorizeJob`) ; Redux ne conserve que des métadonnées sérialisables, l'aperçu d'image reste un `useState` local (règle 22).
  - UI `app/components/vectorize-workspace.tsx` enregistrée dans le shell `/tools` (outil `vectorize`, lazy load, registres session/opérations/résultats).
- **Filtre illustration plate** : 0–40 couleurs accepté, 41–200 avertissement, > 200 refus ; posterize 4 bits et seuil 0,1 % des pixels pour ignorer les liserés d'antialiasing.
- **Profils** : `illustration-couleur`, `personnage-plat`, `logo`, `noir-et-blanc`.
- **Téléchargements** : 7 URL protégées par propriétaire (source, SVG tracé/nettoyé/optimisé, MP4, rapport, template de pose `pose-{n}-1080x1920.png`).
- **Prompt éventuel** : champ facultatif (600 car. max) transmis au job, persisté dans `job.json` et `report.json`, affiché dans l'interface avec bouton « Copier » (règle 13).

## Causes confirmées et résolutions

1. **Module de données Remotion sérialisait la chaîne SVG brute** (`JSON.stringify(svg)`) au lieu d'un arbre → crash au rendu (`Cannot destructure property 'id' of 'node.attrs'` sur une string). Résolution : `tools/svg_to_json.py` convertit le SVG optimisé en arbre JSON (tag/attrs/children), le render-job écrit `SVG_TREE: SvgNode | null` et la composition gère le cas null. Prévention : le contrat du module de données est l'arbre JSON, jamais la chaîne brute.
2. **`getVectorizeJob` retournait null pendant l'exécution** : le cache de scan (5 s) masquait les mises à jour. Résolution : invalidation du cache dans `update()`. Prévention : toute écriture de job invalide le cache de lecture.
3. **Filtre trop strict sur sa propre illustration de validation** : l'antialiasing créait des milliers de couleurs. Résolution : posterize 4 bits + seuil de couverture 0,1 %.

## Validations réalisées

- **Test réel de bout en bout via le service** (source importée → job → MP4) : terminé en ~80 s, 23 couleurs acceptées, 27 chemins / 2 485 → 1 728 points, SVG 21,4 Ko.
- **FFprobe du MP4 produit par le service** : h264, 1080×1920, 30 fps, 5,000 s, 3,0 Mo, décodage sans erreur (`ffmpeg -f null`).
- **9 poses** `pose-1..9.png` générées par le service et servies par la route de fichiers.
- **Flux prompt** : job `logo` sans animation terminé, prompt présent dans job.json et report.json.
- **Tests contrat** : `tests/vectorize-tool-contract.test.mjs` **8/8** (isolation propriétaire/projet, refus photo, conservation des ids, original inchangé avec empreinte SHA-256, idempotence, validité SVG, validité MP4, accès téléchargements) ; `tests/vectorization-test-contract.test.mjs` 4/4.
- `pnpm typecheck` et ESLint verts sur tous les fichiers touchés (passe finale ESLint : deux déclarations inutilisées supprimées dans `tools/vectorize-service.mjs`, contrat 8/8 relu au vert après nettoyage).

## Prévention à conserver

- Ne jamais sérialiser la chaîne SVG brute dans un module Remotion : toujours passer par `svg_to_json.py`.
- L'exécution des jobs est sérialisée (un job actif) : ne pas paralléliser les rendus qui écrivent `remotion/data/vectorize-job-svg.ts`.
- L'original n'est jamais modifié : toute copie part de la source importée, le rapport porte l'empreinte SHA-256 de la source.
- Redux reste limité aux métadonnées du job ; aucune `File`/`Blob`/URL temporaire (règle 22).

## Limites actuelles (choisies pour le MVP)

- Un seul fichier à la fois, un seul job actif, pas de traitement par lots.
- Le SVG regroupé est en 3 couches fixes (`background`/`character`/`prop`) ; la découpe fine par partie de personnage reste celle du test manuel du matin.
- Pas d'accès aux sources internes : l'illustration doit être importée depuis l'interface.
