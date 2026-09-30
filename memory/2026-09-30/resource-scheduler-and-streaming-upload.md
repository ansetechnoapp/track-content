# Ordonnancement RAM/CPU et envoi vidéo en flux — 30 septembre 2026

## Constat

- L’interface du gestionnaire bloquait auparavant une deuxième exécution dans son processus, sans coordonner les tâches lancées depuis les autres services vidéo.
- Les processus de rendu FFmpeg, Remotion et la vectorisation n’avaient pas tous une réservation commune RAM/CPU ni un verrou partagé contre les rendus simultanés.
- Les routes d’envoi vidéo transformaient le formulaire en `FormData` avant d’écrire la vidéo source, ce qui pouvait conserver une grande partie d’un fichier de 250 Mo en mémoire.
- Aucun relevé comparable des pics mémoire par tâche n’était disponible. Les valeurs de ressources de départ doivent donc être traitées comme des estimations.

## Résolution

- Ajout de `tools/resource-scheduler.mjs`: chaque tâche déclare une estimation RAM, un budget de threads et des verrous; des baux atomiques partagés entre processus suivent les PID parent et enfants, attendent lorsque le budget ne passe pas et sont nettoyés après libération ou arrêt.
- Par défaut, l’ordonnanceur garde 8192 Mio disponibles pour le système et limite son budget CPU à la moitié des processeurs logiques. Les variables locales `TRACK_RESOURCE_MIN_FREE_MIB` et `TRACK_RESOURCE_CPU_THREADS` ajustent ces valeurs.
- Les processus enfants reçoivent le nombre de threads du bail via `TRACK_CONTENT_RESERVED_CPU_THREADS` et les variables courantes OpenMP/BLAS/TensorFlow. Les chemins Whispers/ONNX, FFmpeg et Remotion concernés ont aussi une limite explicite de threads ou de concurrence.
- Les rendus vidéo courants et les tâches agent passent par le même ordonnanceur. Les écritures CapCut prennent un verrou partagé; les écritures d’un projet et les mises à jour de l’index des dossiers sont sérialisées. Les rendus FFmpeg/Remotion concernés limitent leurs threads ou leur concurrence.
- Le gestionnaire autorise maintenant plusieurs scripts indépendants à être actifs; leurs ressources et verrous les mettent en file si nécessaire. `pnpm run scripts:resources` montre la mémoire disponible, les limites CPU et les réservations actives.
- `tools/stream-multipart-video.mjs` écrit le contenu de la vidéo directement dans un fichier temporaire et ne conserve en mémoire que les champs de formulaire bornés.

## Validation

- `pnpm run scripts:doctor` : registre cohérent, 29 scripts agent, 5 raccourcis et 45 commandes `pnpm`.
- `node --check` a réussi pour les 21 modules Node touchés; l’AST Python du détecteur ONNX se parse également.
- `pnpm run typecheck` a réussi.
- Le parseur multipart a été exercé avec une vidéo simulée de 2 Mio : les octets écrits et les champs `duration` / `hook` correspondaient à l’envoi.
- Un contrôle ciblé de l’ordonnanceur a vérifié le bail parent, l’héritage du budget de threads, une étape imbriquée et la libération finale.
- `pnpm run scripts:resources` a affiché une réservation contenant le processus parent et son enfant. Après la fin de la commande, l’inspection a confirmé qu’aucun bail ne restait actif.
- Un relevé ponctuel affichait 16 215 Mio libres, une réserve configurée de 8192 Mio et un budget de 4 threads. La mémoire libre varie avec les autres processus.

## Limites conservées

- L’ordonnanceur contrôle l’admission par estimations; il ne pose pas une limite mémoire dure au niveau de Windows et ne peut pas gouverner les logiciels externes lancés sans adaptateur.
- Aucun rendu complet n’a été lancé et aucun pic RAM réel n’a été mesuré; ajuster les estimations après profilage de productions comparables.
- Le lint ciblé n’a pas pu démarrer parce que l’exécutable ESLint est absent de l’environnement. Aucune dépendance n’a été installée pour cette vérification.

## Prévention

- Toute nouvelle tâche de rendu inscrite au registre doit déclarer `resources` (profil, Mio estimés, threads et verrous); tout point d’entrée direct doit prendre un bail partagé et transmettre son environnement aux processus enfants.
- Garder les médias volumineux sur disque et utiliser des flux pour les uploads, téléchargements et empreintes.
- Vérifier les réservations via `pnpm run scripts:resources`; mesurer les pics mémoire avant de présenter une estimation comme une mesure.
