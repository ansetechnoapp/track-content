# Autorisation CLI des rendus HyperFrames

## Contexte

Le 8 octobre 2026, pendant la migration progressive de Remotion vers HyperFrames, l’utilisateur a demandé que le CLI puisse lancer une action protégée après son accord explicite dans la conversation. L’approbation conversationnelle est activée uniquement pour `hyperframes.render`, `video.codex-training-validation-render` et `video.stickman-demo-validation-render`.

## Symptôme observé

- Avant l’ajout de `approve-run`, le CLI refusait les actions de rendu protégées et renvoyait vers Track Content Desktop.
- Le premier run Codex autorisé par conversation a été mis en file, puis a échoué après 5 400 secondes. Il était bloqué dans `Validation de la composition` avec le repli `pnpm dlx hyperframes@0.8.41` et n’a produit aucune vidéo.
- Une autre commande `approve-run` a créé un reçu, mais a échoué avant de lancer le rendu avec `EPERM` lors de la persistance du journal.
- Le run suivant, avec le runtime local du paquet, a atteint 180/1 800 frames, mais la borne interne de 45 minutes était trop courte selon la cadence mesurée. Il a été annulé proprement avant cette borne.
- Le dernier run a franchi la validation et atteint 270/1 800 frames. Le gestionnaire l’a ensuite marqué en échec avec le code Windows `4294967295`; le job HyperFrames est resté en état `running` à 270/1 800 et aucun export final n’a été créé. La cause de cette sortie n’est pas confirmée.

## Cause confirmée

- Le premier lancement depuis le terminal n’avait pas reçu `TRACK_CONTENT_DESKTOP_RUNTIME_DIR`; le service a donc pris son chemin de repli `pnpm dlx` au lieu du moteur et du navigateur déjà assemblés dans le runtime Desktop local.
- La borne de capture de 45 minutes n’était pas compatible avec le débit observé sur le rendu complet Codex.
- La cause de la sortie `4294967295` du troisième run reste inconnue; ne pas l’attribuer à la mémoire, au CLI ou au rendu sans nouvelle preuve.

## Résolution

- Le CLI expose `pnpm run agent:scripts -- approve-run <script-id> --project-id <id> --approval-text <autorisation explicite>`. Le projet doit être indiqué explicitement.
- Le reçu à usage unique conserve le texte d’autorisation et lie l’accord au script, au projet et à l’empreinte des paramètres; il expire après dix minutes. Un reçu de conversation n’est jamais transmis comme reçu Desktop.
- Seules les trois entrées allowlistées ci-dessus acceptent cette voie. Les autres actions protégées restent soumises à leurs règles existantes.
- `tools/render-codex-training.mjs` utilise maintenant une borne de capture HyperFrames de 70 minutes; le délai global du run reste de 90 minutes.

## Prévention

- Depuis un terminal source, fournir le chemin du runtime Desktop local par `TRACK_CONTENT_DESKTOP_RUNTIME_DIR` lorsqu’il est disponible; sinon le service peut utiliser `pnpm dlx`.
- Garder chaque validation sous `work/`, conserver le verrou `heavy-render` et ne pas relancer tant qu’un run ou un autre rendu ne détient ce verrou.
- Émettre un nouveau reçu pour chaque nouvelle exécution; ne pas réutiliser un reçu à usage unique.

## Validation

- `node --check` passe pour les fichiers JavaScript modifiés; `git diff --check` et `rustfmt --check --edition 2024` passent sur les changements ciblés.
- Quatre commandes `approve-run` Codex ont créé des reçus liés au script `video.codex-training-validation-render` et au projet `cli-local`; trois ont lancé le worker. La voie d’approbation conversationnelle a donc été acceptée par le gestionnaire.
- Aucun de ces trois runs n’a produit le WebM final Codex. Le rendu Stickman n’a pas été lancé. Aucune sortie Remotion ou livrable de production n’a été remplacé.

## Limites / risques

- La validation complète des exports Codex et Stickman reste ouverte.
- À la dernière vérification, un autre processus détenait `heavy-render` pour `compare-motion-sequence-capcut-real-media.mjs`; ne pas l’interrompre ni lancer un rendu concurrent.
- Les fichiers `.tsx` restants de `app/` appartiennent à l’application React et ne sont pas des compositions Remotion à convertir.

## Mise à jour du 8 octobre — rendu Codex terminé

- Cause confirmée du précédent échec d’export : HyperFrames 0.8.41 appliquait `ffmpegEncodeTimeout=600000` (10 minutes) et tuait FFmpeg après la capture complète des 1 800 images.
- Correction dans `tools/hyperframes-render-service.mjs` : délai FFmpeg porté à 30 minutes et encodage par lots activé (`PRODUCER_ENABLE_CHUNKED_ENCODE=true`). Le parseur de progression traite aussi les retours chariot (`\r`) utilisés par HyperFrames. Le run final a montré plusieurs processus FFmpeg successifs pour les lots.
- Les demandes de ressources sont harmonisées à 2 304 Mio, y compris le bail imbriqué de génération vocale; le plancher de 8 Gio libres du scheduler n’est donc plus dépassé par l’estimation de 4 Gio.
- Run Codex réussi : `agent-run-77889e8d-2e93-4c87-a560-f5017279caf4`, terminé le 8 octobre à 15:14:14 UTC. Résultat `work/codex-training-hyperframes-validation/codex-formation-60s-preview.mp4` : 60 s, 1080×1920, 30 i/s, audio présent, 8 clips, 15 207 292 octets; manifeste `capcut-manifest.json`.
- Les captures extraites à 5, 30 et 55 s ont été vérifiées visuellement. Après cette validation, le bundle Remotion compilé `work/codex-training-remotion-bundle` a été supprimé : 165 fichiers, 259 675 363 octets. Le chemin a été vérifié dans le dépôt avant la suppression et son absence confirmée. Les rendus et manifestes historiques restent conservés.
- Le premier run Stickman `agent-run-3c1ea6a3-a7cf-48a7-b74e-b50ffaa94038` a expiré après 45 minutes en file, sans commencer de rendu. Cause : `tools/agent-script-runner.mjs` fixait `waitTimeoutMs` des rendus `heavy-render` à 45 minutes, alors que des builds Desktop et d’autres rendus partageaient le verrou.
- Correction : le runner autorise maintenant jusqu’à 2 heures d’attente de ressources pour `heavy-render`; le délai d’attente du CLI a été porté à 4 heures pour couvrir la file et un rendu complet. `node --check tools/agent-script-runner.mjs` et `git diff --check` passent.
- Nouveau run Stickman réussi : `agent-run-71a99828-8759-4dd4-8faf-c35d64defab6`, terminé le 8 octobre à 17:10:02 UTC. `work/stickman-demo-hyperframes-validation/stickman-productivite-60s-v2.mp4` : 60 s, 1080×1920, 30 i/s, 1 800 images, H.264/yuv420p, sans audio, 30 006 017 octets; manifeste `.json` et huit scènes présents.
- Les captures Stickman à 5, 30 et 55 s ont été vérifiées visuellement. Les fichiers de composition Remotion concernés avaient déjà été retirés; aucun bundle Stickman restant n’a été trouvé. Les manifests et MP4 Remotion de production sous `public/demos/` et `project/00000004/` restent préservés comme historique et n’ont pas été promus ni écrasés par les rendus de validation.
