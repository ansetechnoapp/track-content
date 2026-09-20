# Serveur 8789 périmé accepté par dev-local + cockpit sans état vide (2026-09-19)

## Contexte

Après le chantier du 19 septembre (présentation du panneau source Audacity), l'utilisateur relance
`bun run dev` et observe : 404 répétés sur `/api/audio-pipeline/status`, `/api/audacity/projects`
et `/api/audacity/health` côté Vinext, cockpit `/tools?tool=audio` avec un select de projets vide,
et une impression de bug d'affichage (« pipe indisponible (pipo mod-script-pipe) »).

## Faits observés

- Le port 8789 était occupé par un `node tools/speech-removal-server.mjs` démarré le
  **16 septembre 15h51** (vérifié via `Get-Process` / `Get-CimInstance`), donc une instance
  antérieure au chantier Audacity du 17 : elle répondait à `/health` mais renvoyait
  `{"error":"Route vidéo introuvable."}` sur toutes les routes Audacity.
- `tools/dev-local.mjs` considère le serveur vocal comme « déjà disponible » dès que
  `/health` répond `ready:true` ; il n'a donc jamais redémarré l'instance périmée.
- Le select vide du cockpit n'est pas un bug d'affichage : la liste venait du 404 backend.
  Le texte « pipo mod-script-pipe » est une coïncidence typographique
  (« indisponible (active mod-script-pipe) »), pas une donnée du backend.
- Le « double menu déroulant » sur la capture est le menu natif ouvert par l'utilisateur
  au-dessus du select, affichant sa seule option « Sélectionner un projet détecté… ».
- `/api/audacity/health` sonde le pipe Audacity et peut prendre ~8 s (mesuré 8,48 s).

## Cause confirmée

Deux défauts combinés :
1. `dev-local.mjs` accepte une instance dont l'âge du code n'est pas vérifié.
2. Le cockpit n'affiche aucun état quand la liste de projets est vide et le backend muet,
   laissant le select nu sans explication ni action.

## Résolution appliquée

- Arrêt du processus périmé (`Stop-Process -Id 51368`) puis redémarrage du serveur courant
  avec le code du 17 septembre : routes `/api/audacity/*` et `/api/audio-pipeline/*`
  opérationnelles (`status` renvoie `{"watcher":null,"runs":[],...}`).
- `tools/dev-local.mjs` : nouvelle sonde `localServiceIsCurrent` qui exige une preuve que
  l'instance répond avec le code actuel (présence de `"concurrencyLimit"` dans la réponse
  de `/api/audio-pipeline/status`, route instantanée choisie car `/api/audacity/health`
  peut dépasser 8 s). Si une instance périmée occupe le port, échec immédiat avec un
  message explicite (commande `netstat`/`taskkill`) au lieu d'un silence de 90 s.
- `app/components/audio-pipeline-workspace.tsx` : quand la passerelle répond mais qu'aucun
  `.aup3` n'est détecté (hors chargement initial via `isFetching`), affichage d'un état vide
  explicite « Aucun projet .aup3 détecté » avec le conseil (ouvrir/enregistrer le projet dans
  Audacity) et un bouton « Relancer la détection » (`refetchProjects`).
- `app/globals.css` : bloc `.ccs-audacity-empty` co-localisé avec le bloc source Audacity
  du 19/09, adaptation thème sombre `.studio-shell[data-studio-theme="dark"]`.

## Prévention à conserver

- Toute sonde « service déjà disponible » doit vérifier une empreinte du code actuel, pas
  seulement la disponibilité du port : sinon les instances oubliées d'avant un chantier
  masquent silencieusement les nouvelles routes.
- Chaque liste vide détectée côté passerelle doit avoir un état visible avec une action,
  jamais un contrôle nu sans explication.
- Choisir des routes rapides et déterministes pour les sondes de démarrage (éviter les
  routes qui sondent l'environnement, comme `/api/audacity/health`).

## Validation réalisée

- `node --check tools/dev-local.mjs` : OK.
- `pnpm run typecheck` : OK.
- ESLint ciblé (`tools/dev-local.mjs`, `app/components/audio-pipeline-workspace.tsx`) : 0 erreur.
- Tests : motion-visual-story-contract 2/2 (contrat dev-local conservé : `createConnection`,
  `rendererPortOccupied`, `speechPortOccupied`, `renderer || rendererPortOccupied`,
  `speech || speechPortOccupied`), audacity-pipeline-contract 5/5,
  audacity-pipeline 15/15, voice-flow-contract 6/6, tools-cockpit-contract 6/6.
- Vérification réelle : serveur courant démarré, `/api/audio-pipeline/status` et
  `/api/audacity/projects` répondent (liste vide = vérité, aucune liaison faite).
- Validation réelle restante : lier un vrai `.aup3` au projet Studio puis enregistrer une prise.
