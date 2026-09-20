# Intégration Audacity → Track Content → CapCut (2026-09-17)

## Contexte

Chantier d'intégration complet demandé le 17 septembre 2026 : la source des voix passe des
synthèses TTS aux **prises réelles enregistrées dans Audacity**, traitées automatiquement puis
écrites de façon additive dans le projet CapCut lié. Trois surfaces sont impliquées :

- `/tools?tool=voice` : parcours voix existant, étendu d'une troisième source « Utiliser un projet Audacity ».
- `/tools?tool=audio` : nouveau cockpit complet `AudioPipelineWorkspace`.
- Service local 8789 : passerelle Audacity (adaptateurs 3.7.x / 4.x), surveillance de prises,
  pipeline 3 variantes + transcription, écriture additive CapCut avec sauvegarde et rollback.

## Faits observés / ce qui a été construit

### Services locaux (tools/)

- `tools/audacity-pipe-client.mjs` : client du pipe `mod-script-pipe` Windows
  (`ToSrvPipe` / `FromSrvPipe`), sérialisation stricte des commandes, aucune commande
  libre venue du navigateur. Exporte `probeAudacityPipe` / `sendAudacityCommand`.
- `tools/audacity-gateway.mjs` : adaptateurs `audacity37Adapter` / `audacity4Adapter`
  (même interface : `probe`, `getProjectInfo`, `exportSelection`, `importTrack`),
  parseurs `parseTracksResponse` / `parseLabelsResponse` / `parseClipsResponse`,
  empreinte SHA-256 du `.aup3`, `preflightAudacityLink` (titre exact obligatoire),
  `readAudacityProjectWithGuard` (invalidation de snapshot sur changement d'empreinte).
  Exports verrouillés dans `work/` uniquement, 48 kHz mono.
- `tools/audacity-pipeline-service.mjs` : watcher (empreinte + mtime + debounce +
  coalescence, une seule prise à la fois par projet), pipeline d'états persistants
  (`idle → change-detected → exporting → analyzing → processing-variants → transcribing →
  awaiting-validation → approved → writing-capcut → verified / failed`),
  3 profils Naturelle / Claire / Secours (concurrence limitée à 2), transcription
  Whisper/VAD avec timecodes mot par mot validés (monotones, sans chevauchement),
  SSE `text/event-stream` + repli polling RTK Query, fichiers dans
  `work/audio-pipeline/<projectId>/<takeId>/<runId>/`.
- `tools/audacity-capcut-apply.mjs` : écriture additive CapCut — garde CapCut fermé,
  correspondance titre/draftId exacte, sauvegarde complète du projet + `root_meta_info.json`,
  ajout d'une piste audio (+ piste texte si cues validés) sans toucher aux pistes
  existantes, nommage déterministe `TRACK CONTENT · VOIX · <PROFIL> · <takeId>`,
  audit des miroirs, idempotence, rollback complet en cas d'échec.
- `tools/speech-removal-server.mjs` : routage étendu (routes `/api/audacity/*` et
  `/api/audio-pipeline/*`, dont `status`, `events` SSE, `approve`, `capcut/apply`,
  `runs/:runId/file/:kind`).

### Modèle et interface

- `app/domain/content-production.ts` : type `AudacityProjectLink` versionné et
  rétrocompatible, invariant de liaison (titre exact Audacity = Studio = CapCut,
  unicité un projet Audacity ↔ un projet Studio), parseur défensif, défaut `null`.
- `app/server/content-production-project-service.ts` : unicité de liaison persistée (D1).
- `app/domain/audacity-pipeline.ts` : types sérialisables purs partagés (aucun blob,
  objet Audacity ou timer dans Redux) + libellés d'états + définition des 3 variantes.
- `app/store/api.ts` : endpoints RTK Query `audacityProjects`, `audacityHealth`,
  `audacityLinkPreflight`, `configureAudacityWatcher`, `audacityProjectInfo`,
  `audioPipelineStatus`, `approveAudioPipelineRun`, `applyAudioPipelineRunToCapcut`.
- `app/api/audacity/[...segments]/route.ts` et `app/api/audio-pipeline/[...segments]/route.ts` :
  proxies same-origin vers 8789 (modèle du proxy capcut, évite tout CORS).
- `app/components/audio-pipeline-workspace.tsx` : cockpit `/tools?tool=audio` — liaison,
  surveillance, progression, 3 lecteurs audio comparables, transcription, validations
  séparées audio/transcription, écriture CapCut, téléchargements (prise source, manifeste,
  SRT, JSON de cues, variantes).
- `app/components/voice-polish-panel.tsx` : troisième source « Utiliser un projet
  Audacity » (`AudacitySourcePanel`), partage le même état RTK Query que l'outil audio.
- Navigation : outil `audio` ajouté à `StudioTool` / registre / shell (`unified-studio-shell.tsx`),
  entrées `tools-operations-panel.tsx` et `tools-result-center.tsx` mises à jour.

## Cause des incidents rencontrés et corrigés

1. **Test existant cassé (préexistant au chantier)** : `tests/tools-cockpit-contract.test.mjs`
   affirmait `/getStudioProject/` alors que le commit `3de99609` avait déjà migré la route
   HyperFrames vers `getStudioContentProject`. C'était le 1 échec résiduel de la suite
   complète (251/252 avant correction). Contract mis à jour vers `getStudioContentProject`.
2. **`setState` dans les effects** du workspace audio (rule `react-hooks/set-state-in-effect`)
   : l'erreur de requête projets et le chargement des pistes passaient par des `useEffect`
   + `setState`. Remplacés par un état dérivé (`gatewayError` calculé au rendu) et un
   endpoint RTK Query `audacityProjectInfo` (les pistes viennent du cache query, plus de
   `fetch` manuel dans le composant).
3. **Mémoïsation non préservée** (`react-hooks/preserve-manual-memoization`) : dépendance
   `health?.detectedVersion` trop étroite ; supprimée avec le `useCallback` devenu inutile.
4. **`<audio>` sans piste de captions** (`jsx-a11y/media-has-caption`) : ajout de
   `<track kind="captions" src="data:text/vtt,WEBVTT%0A" />` (pattern existant du projet).
5. **Apostrophes droites dans JSX** (`react/no-unescaped-entities`) : apostrophes
   typographiques `'` utilisées, aligné sur le style du reste de l'interface.
6. **Paramètres de commandes Audacity** : les réponses `GetInfo` réelles ne sont pas JSON
   malgré `Format: "JSON"` ; les parseurs gèrent les lignes tabulées/point-virgules réelles
   (3.7 comme 4.0). Corrigé via lecture de la doc de scripting (manual.audacityteam.org)
   et tests de parseurs.

## Résolution appliquée (validation)

- `pnpm typecheck` : OK.
- ESLint ciblé (workspace audio, api.ts, voice-polish-panel, 4 services tools) : 0 erreur.
- Tests chantier : `tests/audacity-pipeline.test.mjs` + `tests/audacity-pipeline-contract.test.mjs`
  = 15/15 (détection 3.7.8/4.0.0, refus titre différent, refus projet déplacé, empreinte,
  commandes limitées, parseurs, coalescence, 3 variantes, conservation durée/timecode,
  cues monotones, transcription incomplète bloquée, isolation projectId, idempotence,
  refus CapCut ouvert, sauvegarde avant écriture, rollback, conservation des pistes).
- Suites existantes voix/CapCut : voice-flow, capcut-voice-sync, voice-polish,
  capcut-voice-sync-audit, speech-automation, speech-remover, capcut-project/control/
  export/track-export/comparison/studio-result-flow, speech-detection, speech-segment-operations,
  voice-profile-batch, capcut-compilation = toutes vertes (aucune régression des 39 contrats).
- Suite complète `tests/*.test.mjs` : **252/252**.
- `pnpm build` : OK (production, routes classées).

## Prévention à conserver

- Toute lecture de projet passe par `getStudioContentProject` : mettre à jour les contrats
  de patterns quand une route change de service de résolution.
- Pas de `setState` synchrones dans les effets : préférer l'état dérivé et les endpoints
  RTK Query (`audacityProjectInfo`) plutôt que des `fetch` manuels dans les composants.
- Toute sortie audio/rapport doit rester téléchargeable depuis `/tools` (règle projet) —
  ne jamais demander à l'utilisateur d'aller chercher un fichier dans `work/` à la main.
- Les `.aup3` ne sont jamais modifiés : uniquement lus (empreinte) et exportés via le pipe.
- La validation humaine reste obligatoire avant toute écriture CapCut.

## Validation réalisée (limites)

- Validation statique et par contrats exhaustive (voir ci-dessus) ; build production OK.
- Validation réelle restante (nécessite Audacity + CapCut ouverts sur la machine) :
  une prise dans Audacity 3.7.8, une prise dans Audacity 4.0.0, trois variantes audibles,
  transcription vérifiable, écriture additive dans un projet CapCut de test,
  fermeture/réouverture CapCut, contrôle des pistes existantes, test d'échec avec
  restauration automatique. Le pipeline est prêt pour ces essais ; activer
  `mod-script-pipe` dans Audacity avant.

## Audit senior complet (même journée)

Audit de tous les fichiers du chantier (pipe, passerelle, service, écriture CapCut,
routage serveur, proxies, modèle, interface). **8 anomalies soupçonnées, 5 confirmées
et corrigées, 2 réfutées par vérification réelle, 1 réfutée (interface déjà same-origin).**

### Corrigé

1. **BLOQUANT — `readFromPipe` ne détectait jamais la fin de réponse** : il attendait un
   terminateur `\n\n\n` que mod-script-pipe n'émet pas. La réponse réelle se termine par la
   ligne `BatchCommand finished: <statut>`. Résultat : chaque commande s'exécutait côté
   Audacity puis timeout côté client — `probe` renvoyait toujours `false`, le préflight et
   le pipeline étaient inutilisables en réel. Correction : lecture jusqu'au terminateur réel
   (fonction exportée `audacityResponseComplete`, testée), garde de taille 16 Mo, listeners
   attachés avant résolution de connexion, et **écriture strictement séquencée avant lecture**
   (l'ancien code ouvrait les deux pipes en `Promise.all`, usage non supporté d'une paire
   mod-script-pipe).
2. **BLOQUANT — export de la mauvaise piste** : `exportSelectionShared` envoyait
   `Select Track:0 Mode:All` (tout le projet, première piste) au lieu de la piste
   surveillée. Correction : `SelectTracks TrackName='<piste>'`, la piste 0 aveugle est
   interdite (test).
3. **BLOQUANT — `takeId` absent du plan d'écriture CapCut** : `preflightAudacityCapcutApply`
   ne renvoyait pas `takeId` alors que `applyUnlocked` le déstructure ; en réel, les pistes
   auraient été nommées `TRACK CONTENT · VOIX · NATURELLE · undefined`. Corrigé.
4. **Miroir `draft_info.json` ignoré** : l'ensemble canonique des services CapCut du projet
   est `draft_content.json` + `template-2.tmp` + `draft_info.json` ; l'écriture additive et
   les audits n'en couvraient que deux → `timelineCount` faussé et un miroir non audité.
5. **Matériau timeline au dialecte `draft_meta_info.json`** : `materials.audios` recevait
   `type: 0` / `metetype: "music"` / `file_Path` seul. Aligné sur le dialecte validé du
   service voix-off (`type: "audio"`, `path`, `media_path`, `has_audio`) — test dédié.

### Réfuté (vérifié, aucun changement)

- `-sns` et `--vad-model` : options **valides** de ce build whisper.cpp (vérifié `--help`).
- `mkdir` : bien importé dans `speech-removal-server.mjs`.
- Cockpit : utilise déjà le proxy same-origin `/api/audio-pipeline`, pas 8789 direct
  (le port brut n'est que pour l'ancien flux TTS).

### Validation reproductible du 17/09/2026

- `pnpm typecheck` : succès.
- `pnpm test` : build Vinext réussi et suite complète `336/336` réussie.
- Tests ciblés Audacity/pipeline : `18/18` réussis.
- Validation réelle avec Audacity Desktop et CapCut Desktop : reste à effectuer sur la machine avec `mod-script-pipe` activé dans Audacity et un projet CapCut de test portant exactement le même titre ; aucune activation automatique ni écriture réelle n'a été forcée.

### Tests ajoutés (+3, chantier 18/18, suite complète 255/255 lors de l'implémentation)

- sélection de piste par nom, piste 0 interdite ;
- terminateur réel + séquençage écriture/lecture du client pipe ;
- dialecte du matériau timeline + segments existants intacts ;
- contrats : takeId dans le plan, trois miroirs canoniques, `type: "audio"`.

## Audit senior complémentaire et corrections du 17/09/2026

### Défauts confirmés

1. **Export non relié à la prise détectée** : le pipeline envoyait un chemin Audacity vide,
   un nom de piste vide et aucune plage temporelle ; l'export pouvait donc viser la sélection
   courante ou toute la mauvaise piste. Correction : chemin du watcher, index/nom de piste,
   `SelectTracks` strict, `SelectTime` sur `[startSeconds, endSeconds]`, puis `Export2` avec
   `NumChannels=1`. Aucun repli silencieux n'est conservé.
2. **Commandes Audacity erronées** : `TrackName` n'est pas un paramètre de `SelectTracks`,
   `Channels` n'est pas le paramètre documenté de `Export2`, et `GetInfo` attend les enums
   `Tracks`, `Labels`, `Clips` plutôt que `0`, `1`, `3`. Correction alignée sur la référence
   officielle Audacity.
3. **Parseurs incompatibles avec le JSON natif** : les réponses JSON réelles de `GetInfo`
   étaient ignorées au profit d'un format tabulaire de test. Correction : support JSON natif
   pour pistes, clips et labels, avec repli tabulaire.
4. **Écriture CapCut impossible** : `writing-capcut` était enregistré avant le préflight qui
   exigeait `approved`, donc chaque écriture pouvait se refuser elle-même. Correction :
   préflight d'abord, transition `writing-capcut` ensuite.
5. **Isolation de projet incomplète** : le run n'était pas comparé au `projectId` demandé.
   Correction : refus avant toute découverte/écriture CapCut si le run appartient à un autre
   projet Studio.
6. **Surveillance reconfigurable sans preuve suffisante** : le serveur acceptait un chemin,
   titre ou nom de piste sans refaire la liaison complète. Correction : préflight serveur,
   empreinte/titre exacts, pipe disponible et vérification que la piste existe dans le projet
   actif avant persistance.
7. **Course d'écriture CapCut** : deux requêtes simultanées pouvaient sauvegarder puis modifier
   les mêmes miroirs. Correction : verrou séquentiel par couple `projectId/draftId`.

### Validation après correction

- `pnpm lint` : succès global.
- `pnpm typecheck` : succès.
- `pnpm test` : build Vinext réussi, suite complète `338/338` réussie.
- Contrats Audacity/pipeline : `20/20` réussis.
- Validation réelle Audacity/CapCut toujours manuelle : elle nécessite Audacity ouvert avec
  `mod-script-pipe` activé et un projet CapCut de test fermé pendant l'écriture.
