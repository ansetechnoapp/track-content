# Import client du catalogue vocal TTS — 12 novembre 2026

## Contexte

Diagnostic de l’espace **Outils web** dans Track Content Desktop. Le dernier bundle disponible `0ab7163e417cb021cd65ba3f35a42958762114393e8bf9ba65dc0b16f26cc988` a été lancé après vérification de son empreinte. Le serveur local était déjà actif sur `127.0.0.1:3100`.

## Symptôme observé

La capture fournie montrait l’espace bloqué sur « Préparation de votre espace de production », avec `SESSION_STARTUP_TIMEOUT` après une réponse HTTP 500 de `/api/desktop/session`. Lors du diagnostic, cette route et `/tools` répondaient HTTP 200; la réponse de session annonçait D1 prête. L’ouverture de `/tools?tool=voice` dans le CEF a ensuite révélé une erreur Vite : `node:fs` avait été externalisé et `readFileSync` était appelé depuis le client.

## Cause confirmée

`app/components/voice-polish-panel.tsx` est un composant client et importe `TTS_DEFAULT_VOICE_KEY` depuis `tools/tts-voice-catalog.mjs`. Ce module lisait immédiatement `tts-voice-catalog.json` avec `readFileSync` au niveau supérieur. Le navigateur ne peut pas utiliser ce module Node; le bundle client échouait au chargement du panneau vocal.

Le HTTP 500 initial de la sonde n’a pas été reproduit : les journaux Desktop disponibles sont antérieurs à cette session. Il ne faut pas présenter cette réponse HTTP comme la cause technique confirmée de l’erreur Vite.

## Résolution

Dans `tools/tts-voice-catalog.mjs`, le `readFileSync` a été remplacé par un import statique `import voiceCatalog from "./tts-voice-catalog.json" with { type: "json" };`. Le catalogue reste une source unique partagée par les consommateurs Node et le bundle navigateur.

## Prévention

Tout module importé par un composant client doit rester compatible avec le navigateur, y compris son initialisation au niveau supérieur. Garder les lectures de fichiers et autres API Node dans des modules exclusivement serveur; importer statiquement les données JSON utilisées côté client.

## Validation

- `node --check tools/tts-voice-catalog.mjs` et import Node direct réussis; le catalogue expose 15 voix autorisées.
- Le module servi par Vite importe désormais `/tools/tts-voice-catalog.json?import` et ne contient plus `node:fs`.
- Après rechargement CDP de la page, la capture CEF montre l’outil **Nettoyage voix off**, le projet actif et **Données D1 synchronisées**; le statut Desktop confirme `session_ready`, `document_loaded` et `project_context_resolved`, sans erreur.
- Aucun test automatisé n’a été exécuté.

## Limites

La réponse HTTP 500 de la capture initiale reste une anomalie distincte non reproduite. Le service local et l’interface `/tools` sont actuellement opérationnels.
