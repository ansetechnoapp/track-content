# Reçu JSON Edge TTS tronqué dans le journal des scripts — 12 novembre 2026

## Contexte

Dans Studio de montage → Audio → Sources, l’utilisateur a montré la modale Edge TTS avec le message « La commande vocale s’est terminée sans reçu JSON. » Le parcours concerné est l’audition native : le code prépare une demande v2 groupant quatre profils pour la voix sélectionnée. L’image confirme le symptôme dans l’interface; elle ne révèle pas le contenu du run local.

## Symptôme observé

Le runner signale une exécution terminée, mais la couche Rust ne trouve pas de reçu JSON valide dans les messages stdout et refuse d’inscrire le résultat vocal.

## Cause confirmée

- `voice_tts.rs` prépare une demande d’audition `schema_version: 2` avec quatre profils (`natural`, `warm`, `clear`, `dynamic`).
- `native-tts-runner.mjs` renvoie le reçu groupé comme une seule ligne JSON; le reçu contient les quatre résultats et leurs artefacts agrégés.
- `agent-script-runner.mjs` passait stdout au journal commun, dont la limite par défaut est 4 000 caractères. `appendAgentRunLog` tronquait alors la ligne sans préserver sa validité JSON.
- `visual_variation_ui.rs::process_voice_tts_run` parse chaque message stdout dans son intégralité. Le JSON tronqué échouait, ce qui produisait le message observé; le runner Node marquait néanmoins le processus `completed` parce que son code de sortie était zéro.
- Mesure hors réseau avec les fonctions de construction de reçus et des chemins Desktop représentatifs : reçu v2 de précontrôle 4 794 caractères; reçu v2 de génération 14 195 caractères. Ces mesures confirment que le plafond de 4 000 est trop bas; elles ne constituent pas une inspection du run utilisateur.

## Résolution

`tools/agent-script-runner.mjs` applique maintenant la limite structurée existante de 16 384 caractères à `audio.tts-preflight` et `audio.tts-generate`, comme il le faisait déjà pour `audacity.run-files`. Les deux reçus mesurés tiennent dans ce plafond et restent bornés par la limite commune du journal.

## Prévention

Tout script dont stdout sert de reçu JSON doit être inscrit dans `STRUCTURED_STDOUT_SCRIPT_IDS`; ne pas journaliser un reçu machine avec la limite de ligne réservée aux messages humains.

## Validation

`node --check tools/agent-script-runner.mjs` et `git diff --check -- tools/agent-script-runner.mjs` passent. Les tailles des reçus ont été mesurées sans exécuter Edge TTS, sans requête réseau et sans lire le texte de narration depuis un run. Aucun run utilisateur local n’était disponible dans les dossiers de runs consultés. Aucune synthèse réelle, suite de tests ou build natif n’a été lancé. Le pont Node est persistant (`ScriptBridge::start`) : la session Desktop déjà ouverte doit être relancée pour charger le runner modifié; ce redémarrage n’a pas été effectué.

## Limites

La limite structurée de 16 384 caractères laisse environ 2 200 caractères de marge sur la génération groupée mesurée. Si le schéma des reçus ou les chemins Desktop s’allongent, il faudra ajuster cette limite ou faire transiter le reçu hors des logs; une future évolution du format ne doit pas dépasser silencieusement le plafond.

## Blocage du reçu de précontrôle groupé — 12 novembre 2026

Un second incident a laissé la modale sur « Validation du reçu de précontrôle en cours… » alors que le run était terminé. Le reçu complet du run actuel était un `track-content-voice-tts-batch-preflight-v1`, avec `batchId`, et le contrôle de la modale ne lisait que `requestId`. Le reçu v2 valide était donc ignoré; ce cas est distinct de l’ancien JSON tronqué à 4 000 caractères.

La comparaison passe maintenant par `voice_tts_preflight_request_id`, qui lit `requestId` pour le reçu individuel v1 et `batchId` pour le reçu groupé v2. L’état TTS conserve le run correspondant à la demande courante plutôt que de dépendre uniquement de `scripts.run`; le worker accepte aussi `succeeded` comme statut terminé, comme l’interface. Les délais d’inscription et de validation sont bornés à 60 secondes pour le précontrôle et 120 secondes après une génération terminée. Une panne ou une attente expirée met la modale en erreur avec une marche à suivre; pour un précontrôle, le message précise qu’aucune synthèse n’a été lancée, tandis qu’après génération il demande de vérifier le journal pour éviter un doublon.

Prévention : pour tout reçu vocal, corréler le type de contrat avec son identifiant versionné (`requestId` v1 ou `batchId` v2), puis borner l’attente UI et le traitement asynchrone. Un run réussi sans reçu exploitable ne doit jamais laisser l’interface indéfiniment en attente. Le cache UI vérifie aussi que le script correspond à l’étape encore active, pour qu’un statut tardif de précontrôle ne remplace pas celui de génération.

Vérifications de ce correctif : `rustfmt --check` sur `editing_studio_ui.rs` et `visual_variation_ui.rs`, ainsi que `git diff --check`, passent. `cargo check` n’a pas abouti : il s’arrête sur une erreur préexistante et hors de ce correctif dans `src/editing_studio/skill_catalog.rs:219` (emprunt mutable sans `mut` à la déclaration `database`). Cette modification locale n’a pas été changée ici. Aucune suite de tests, build déployable ou capture post-relance n’a été lancé; le build courant inclut d’autres changements locaux non revus.
