# L12 — Jobs Vectorize, image source et publication Desktop

## Contexte

Le lot L12 visait le cycle des jobs Vectorize dans `tools/vectorize-service.mjs`, son usage du scheduler partagé, le contrat d’entrée image entre le serveur et le pipeline Python, puis la publication des artefacts par le runner Desktop. Le contrat métier à préserver reste l’isolation par propriétaire/projet, les statuts de job, la source immuable et le pipeline VTracer → SVGO → HyperFrames.

L’audit du 7 octobre 2026 a été réalisé en lecture seule avant les correctifs. Il a constaté que la chaîne `persistChain` restait rejetée après une erreur, que les JSON étaient écrits directement dans leur destination, et que les erreurs de lecture/décodage étaient ramenées à une absence. Un job pouvait être visible avant que sa source soit copiée, et `completed` pouvait être persisté avant `report.json`. L’annulation n’était pas transmise au bail du scheduler. Les limites d’image Desktop et serveur divergeaient; le fichier alias `source.png` pouvait contenir des octets JPEG/WebP. La publication Desktop n’avait pas de reçu reprenable validé contre l’inventaire complet.

## Symptômes observés

- Une erreur disque pouvait empêcher toute sauvegarde ultérieure dans le processus et laisser une source ou un job incomplet visible à la reprise.
- Une erreur de lecture ou un JSON invalide pouvait ressembler à un job ou une source absente; des erreurs d’accès fichier pouvaient ressembler à une sortie non produite.
- Un état `completed` pouvait précéder le rapport final; une annulation pouvait rester en attente du bail.
- Les processus enfants accumulaient stdout/stderr en mémoire sans limite ni délai maximal, et leur inscription au bail pouvait se résoudre après l’événement de fermeture sans libérer le PID.
- Les validations d’image ne partageaient pas les mêmes limites : le runner Desktop imposait 10 Mio, 8 000 px par côté et 24 Mpx, tandis que le serveur vérifiait seulement une partie du contrat.
- La copie Desktop pouvait être interrompue sans reçu durable. Une réparation ne doit pas traiter un lien symbolique présent dans le dossier de résultats comme une destination de fichier normale.

## Cause confirmée

La persistance initiale utilisait une promesse globale sans récupération après rejet, une écriture directe sur les fichiers finaux et des `catch` trop larges. Le cycle de création rendait le job visible avant la copie complète de la source. La transition terminale et l’écriture du rapport étaient ordonnées à l’envers. Les limites image étaient codées indépendamment aux frontières serveur, Python et Desktop. Le publisher vérifiait les sorties mais n’avait pas de reçu atomique complet qui puisse prouver une publication terminée.

## Revue de clôture

La revue indépendante après le premier passage de tests a trouvé trois écarts que les fixtures initiales ne couvraient pas : le service renvoyait le vrai MIME JPEG/WebP alors que le runner supposait PNG; le préflight Desktop vérifiait les dimensions sans comparer le format Pillow à l’extension; et une reprise après arrêt pendant le rendu pouvait conserver un rapport terminal divergent du job. Les fixtures simulaient un MIME PNG pour `source.png`, ce qui contournait le vrai contrat service → runner.

Ces défauts sont corrigés et couverts par un test qui appelle le vrai service local sur fichiers temporaires, un contrôle de format Pillow avant bail/rendu et une vérification de signature des octets relus avant création du job. La reprise marque comme échoués tous les états encore en travail et réaligne le rapport avant de servir le job. La revue a également relevé la création possible de dossiers hors bibliothèque si un parent est un lien symbolique; la publication crée maintenant les segments un à un et vérifie chacun avant d’écrire un artefact.

## Résolution appliquée

- Nouveau `tools/vectorize-json-store.mjs` : erreurs de persistance typées, cause et `causeCode` conservés, `ENOENT` seul traité comme absence, JSON mal formé distingué d’une erreur d’E/S, écriture temporaire unique puis renommage et file par chemin qui reprend après une écriture rejetée.
- `tools/vectorize-service.mjs` : création de source et de job dans un dossier `.pending` renommé après préparation; idempotence limitée au propriétaire, projet, source, profil, option d’animation et prompt normalisé; champ `sourceMimeType` persisté; source servie sous son MIME réel; rapport préparé avant l’état `completed`; signal d’annulation transmis à `withResourceLease`; erreur des tâches détachées consignée et transition d’échec tentée.
- `tools/vectorize-service.mjs` : stdout plafonné à 8 Mio, stderr limité à une queue de 16 Kio, processus enfants bornés à 30 minutes; une sortie stdout réussie tronquée devient une erreur explicite. ffprobe et le décodage FFmpeg fonctionnent désormais en asynchrone. Si le processus ferme avant la fin de `registerResourceProcess`, le callback de libération est exécuté lorsqu’il arrive; les erreurs de libération sont consignées. À la reprise, les états `queued`/`running`/`cleaning`/`optimizing`/`rendering` deviennent explicitement échoués et le rapport dérivé est réaligné sur cet état.
- Le contrôle des dépendances Python utilise `importlib.util.find_spec`; il n’interprète plus tout échec d’exécution de l’interpréteur comme une dépendance manquante à installer. Les erreurs de vérification de l’environnement conservent leur cause.
- `tools/capcut-track-export-service.mjs` : pré-stat de la photo CapCut avant lecture, contrôle de taille répété après lecture contre une modification concurrente, et codes/cause distincts pour absence, lecture impossible et taille dépassée. La route convertit le code stable de taille en HTTP 413.
- `tools/speech-removal-server.mjs` et `tools/vectorize_pipeline.py` : limites communes 10 Mio / 8 000 px par côté / 24 Mpx; contrôle du type et des dimensions à l’ingestion, puis ouverture, vérification Pillow et refus structuré avant l’analyse couleur et VTracer.
- `tools/vectorize-native-runner.mjs` : préflight qui confronte le format décodé Pillow à l’extension avant le bail/rendu, puis vérification de signature après relecture des octets; publication reprenable avec inventaire exact, MIME, tailles, empreintes et liaison `projectId`/titre/`draftId`/révision; rapport filtré et vérifié; reçu écrit par temporaire puis renommé en dernier. Les répertoires parents et artefacts sont vérifiés sans suivre de lien symbolique avant la création et l’écriture.

## Recommandations générales retenues

1. Attendre la fin de chaque écriture d’un même fichier. Pour préserver le dernier snapshot, écrire dans un temporaire unique du même dossier, puis renommer; sérialiser les écritures concurrentes par cible et permettre à la file de continuer après l’échec d’une opération. La documentation Node indique que plusieurs `fsPromises.writeFile()` simultanés sur la même cible sans attendre leur promesse ne sont pas sûrs ([Node.js — File system](https://nodejs.org/download/release/v22.18.0/docs/api/fs.html)). Le package maintenu `write-file-atomic` suit le schéma temporaire-renommage, nettoie un temporaire après erreur et sérialise les écritures concurrentes par fichier dans le processus ([npm — write-file-atomic](https://github.com/npm/write-file-atomic)).
2. Classifier les erreurs à partir d’un code stable, pas du texte destiné à l’utilisateur; garder `cause` lorsqu’une erreur de frontière reçoit un message et un code plus adaptés. Node indique que `error.code` est plus stable entre versions mineures que `error.message` et documente `error.cause` pour préserver l’erreur source ([Node.js — Errors](https://nodejs.org/download/release/v22.18.0/docs/api/errors.html)).
3. Ne pas présenter une file locale en mémoire comme une coordination inter-processus. Si plusieurs processus doivent écrire dans un même stockage, ajouter un verrou réellement partagé ou adopter une base transactionnelle; SQLite garantit l’atomicité de commit au niveau de ses transactions, avec un coût de modèle et d’exploitation supérieur à un fichier par job ([SQLite — Atomic Commit](https://www.sqlite.org/atomiccommit.html)).

Ces références générales motivent les choix du dépôt; elles ne prescrivent pas à elles seules une base ni une architecture de jobs.

## Décisions propres à Track Content

- Garder le JSON et les fichiers comme stockage du MVP, car les artefacts du pipeline sont déjà des fichiers et les écrivains sont prévus sur des racines séparées par défaut : serveur Web sous `work/vectorize-jobs`, runner Desktop sous `%LOCALAPPDATA%\TrackContent\Desktop\artifacts\vectorize\jobs`.
- La sérialisation du store est **mono-processus**. Ne pas pointer simultanément serveur Web et runner Desktop vers le même `TRACK_VECTORIZE_ROOT`; un besoin de racine commune imposera d’abord un verrou inter-processus ou une migration transactionnelle. Le code actuel ne détecte pas automatiquement une telle collision.
- Seuls `ENOENT` et l’absence confirmée représentent une donnée absente. Les erreurs d’accès, de lecture ou JSON mal formé doivent être visibles et conserver leur cause; l’API peut traduire cette erreur, mais ne doit pas prétendre que le job n’existe pas.
- Rendre un job visible seulement après préparation de la source et de `job.json`; rendre `completed` visible seulement après écriture du rapport correspondant. En cas d’échec de sauvegarde, conserver l’échec secondaire dans le journal au lieu de masquer l’erreur du pipeline.
- Un job demandé avec un autre prompt ou une autre option d’animation ne doit pas recevoir un ancien résultat idempotent. Garder les identités du propriétaire et du projet dans la comparaison.
- Garder le MIME et l’extension cohérents avec les octets de la source; les noms `source.png` et autres alias du service ne changent pas le format réel.
- Le reçu Desktop est la marque de publication complète. Il n’est valide qu’après contrôle de l’inventaire exact, des types MIME, des tailles, des SHA-256 et des métadonnées du projet; aucun export CapCut n’est inclus dans cette publication.
- Le point HTTP vérifie les signatures et dimensions du conteneur; Pillow reste l’autorité de décodage avant analyse et VTracer. `readCapcutDraftImage` pré-state la taille avant lecture puis la recontrôle sur les octets lus pour couvrir un changement concurrent.

## Validation

- `node --test tests/vectorize-json-store.test.mjs` : 3/3 réussis — ancien snapshot préservé, reprise de la file après échec, différence absence/JSON/E/S et assertions de cycle de vie, de sortie bornée et de libération tardive.
- `node --test tests/vectorize-image-contract.test.mjs` : 2/2 réussis — en-têtes PNG/JPEG/WebP et limites du pipeline avant analyse/VTracer.
- `node --experimental-strip-types --test tests/vectorize-native-runner.test.mjs` : 12/12 réussis — contexte Desktop, contrôle de format, reprise, manifeste, idempotence du reçu, réparation, MIME source, annulation et liens symboliques dans les artefacts et parents.
- `node --test tests/vectorize-service-publication-contract.test.mjs` : 1/1 réussi — le MIME renvoyé par le vrai service est accepté par le publisher Desktop; un snapshot interrompu avec un rapport `completed` est repris en échec avec un rapport réaligné.
- ESLint ciblé sur les modules et tests JavaScript modifiés, `node --check` sur les modules `.mjs` modifiés et `git diff --check` ciblé réussis. Les quatre fichiers de tests totalisent **18/18** réussis.
- Les tests utilisent des répertoires temporaires, en-têtes synthétiques et un faux VTracer. Aucun rendu réel, serveur, brouillon CapCut, export ni base de projet n’a été utilisé.

## Limites et suite

- Le contrat de racine commune multi-processus n’est pas pris en charge et reste configurable; il faut garder les racines séparées.
- Le trajet HTTP complet, un rendu HyperFrames réel et l’export dans un vrai brouillon CapCut restent à qualifier dans leurs lots dédiés.
- Le serveur valide les en-têtes sans décoder le média à l’ingestion; le pipeline Python vérifie l’image avant les calculs coûteux.
- L8e est clôturé dans le plan de réforme. Le prochain lot est L8f : audit du nettoyage des copies temporaires SQLite, notamment les erreurs secondaires qui pourraient laisser un résidu tout en masquant l’échec primaire. L13, packaging et documentation d’exploitation, commencera après la clôture de L8f; L14 traitera ensuite le registre de projet et CapCut.
