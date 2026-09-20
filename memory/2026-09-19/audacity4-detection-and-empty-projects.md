# Détection Audacity 4 manquée et projets .aup3 jamais enregistrés (2026-09-19)

## Contexte

Après le correctif « serveur 8789 périmé » du même jour, l'utilisateur relance `bun run dev` et observe encore des 404
(`/api/audio-pipeline/status`, `/api/audacity/projects`, `/api/audacity/health`) côté Vinext, un cockpit
`/tools?tool=audio` sans aucun projet détecté (double menu déroulant bleu sur la capture), et la note
« Version détectée : aucune · Audacity fermé · pipe indisponible » alors qu'Audacity 4.0 est visiblement ouvert
(écran « Projets » avec « Sans titre » et « Sans titre2 »).

## Faits observés

- Les 404 du log datent de 12:54 ; le processus 8789 remplacé à 13:32 (correctif précédent) est resté en place.
  Au moment du diagnostic, 8789 répond 200 sur `/api/audio-pipeline/status` et `/api/audacity/health`, en direct et
  via le proxy web 3100. Le log était donc un état dépassé, pas une panne courante.
- `/api/audacity/health` renvoyait `installations: []` et `running: false` alors que
  `Get-Process audacity*` montrait `C:\Program Files\Audacity 4\bin\Audacity4.exe` en exécution.
- Recherche disque : aucun fichier `*.aup3` sous `Documents`, `Desktop`, `Downloads`, `OneDrive` ni dans le profil.
  Les projets Audacity « Sans titre » / « Sans titre2 » n'ont jamais été enregistrés.
- `PATCH /api/idea-drafts/… 409` : conflit attendu des sauvegardes différées concurrentes (révision D1 plus récente),
  mécanisme de résolution conçu, sans perte ; à observer mais pas un incident.
- Warning Vinext `optimizeDeps.exclude` sur `app-prefetch-fetch-queue.js` : cosmétique.

## Cause confirmée

1. `detectAudacityInstallations()` ne proposait que des chemins se terminant par `audacity.exe`, or l'installation
   réelle est `C:\Program Files\Audacity 4\bin\Audacity4.exe` : l'installation n'était jamais trouvée.
2. `audacityRunning()` filtrait `tasklist` avec une regex exigeant le suffixe `.exe` exact ; les noms du type
   `Audacity4.exe` (sans suffixe capturé par le motif) étaient écartés : « Audacity fermé » à tort.
3. La liste des projets était vide pour une raison légitime : aucun `.aup3` n'existe tant que l'utilisateur n'a pas
   fait « Fichier → Enregistrer le projet » dans Audacity. La liaison exige un fichier `.aup3` du titre exact du
   projet Studio (règle d'identité), donc rien à lier.
4. Le select projet restait affiché au-dessus de l'état vide : en cliquant, le menu natif s'ouvrait avec sa seule
   option placeholder, d'où le « double menu bleu » trompeur.
5. `mod-script-pipe` n'est pas activé dans Audacity 4 (Préférences → Modules) : `scriptPipeAvailable: false` est
   exact ; c'est le canal requis pour lire pistes/clips et exporter les prises.

## Résolution appliquée

- `tools/audacity-gateway.mjs` : ajout de `C:\Program Files\Audacity 4\bin\Audacity4.exe`,
  `C:\Program Files\Audacity\bin\Audacity4.exe` et conservations des chemins historiques ; override
  `AUDACITY_4_BIN` intact. Filtrage des processus assoupli (contient « audacity », insensible à la casse).
- `app/components/audio-pipeline-workspace.tsx` : select projet masqué quand la liste est vide ; l'état vide affiche
  désormais le titre exact à donner au fichier (« nomme-le exactement « {titre Studio} » ») ; la note de santé
  affiche l'installation détectée (libellés) quand `detectedVersion` est vide au lieu de « aucune ».
- Service 8789 redémarré avec le correctif : health renvoie maintenant
  `installations: [{appVersion: "4.x", label: "Audacity 4", executable: "C:\Program Files\Audacity 4\bin\Audacity4.exe"}]`
  et `running: true`.

## Prévention à conserver

- Toute détection d'exécutable Windows doit couvrir les noms versionnés (`Audacity4.exe`) et rester surchargeable
  par variable d'environnement (`AUDACITY_4_BIN`, `AUDACITY_3_BIN`).
- Le diagnostic « aucun projet détecté » doit d'abord vérifier l'existence physique des `.aup3` : Audacity 4 garde
  ses projets récents en mémoire d'accueil sans créer de fichier.
- Un état vide de select doit masquer le contrôle, pas seulement ajouter un message en dessous.
- La sonde de fraîcheur de `dev-local.mjs` (mise en place plus tôt) reste la référence : ne jamais considérer un 8789
  « disponible » sans vérifier ses routes Audacity.

## Validation réalisée

- `/api/audacity/health` : installations détectées, `running: true` (correctif vérifié en direct).
- Proxy web 3100 → 8789 : 200 sur `/api/audacity/health`.
- Typecheck `pnpm run typecheck` : OK. ESLint ciblé (`tools/audacity-gateway.mjs`,
  `app/components/audio-pipeline-workspace.tsx`) : 0 erreur.
- Tests : `audacity-pipeline` 15/15, `audacity-pipeline-contract` 5/5, `tools-cockpit-contract` 6/6.

## Reste à faire côté utilisateur (hors code)

1. Dans Audacity 4 : activer `mod-script-pipe` (Préférences → Modules → Activé) puis redémarrer Audacity.
2. Enregistrer le projet de prises : Fichier → Enregistrer le projet, titre exactement égal au titre Studio
   (ex. `nextest1.aup3`), idéalement dans `Documents` (racine de détection).
3. Dans le cockpit : sélectionner le projet, choisir la piste de prise, « Lier et surveiller ce projet ».
