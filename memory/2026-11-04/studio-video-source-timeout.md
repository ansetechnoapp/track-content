# Studio — délai et reprise du chargement vidéo

## Symptôme et faits observés

La capture native du 4 novembre montre l’aperçu de la composition avec `Le chargement de la vidéo source a dépassé 15 secondes`, `networkState=2`, `readyState=0`, `mediaError=0` et une URL `/media/<jeton>` du serveur loopback du Studio.

Le port appartenait au processus Desktop actif. Un GET de plage ouverte a renvoyé `206 Partial Content` et les 13 173 237 octets annoncés; le même téléchargement limité à 1 Mo/s a aussi reçu la longueur complète en 12,38 s. FFprobe a lu le fichier depuis cette URL : H.264 High 576 × 1024, AAC HE-AACv2, durée 155,367 s. Une inspection CDP en lecture seule a ensuite trouvé deux éléments vidéo utilisant le même jeton, tous deux en `readyState=4`, `networkState=1`, sans erreur média. Le navigateur a donc fini par charger la source malgré l’erreur affichée.

L’historique Resource Timing contient une requête vidéo de 15,66 s sans corps rapporté, puis une requête de plage `206` de 2 982 389 octets en 123 ms. Le serveur n’enregistre pas les requêtes HTTP; le statut et le corps de la toute première requête ne peuvent pas être confirmés rétrospectivement.

## Cause confirmée et limite

Le message restait affiché après reprise : `waitFor` déclenchait une échéance absolue après 15 s, sans suivre la progression réseau ni relire `readyState` à l’échéance. En parallèle, `PlayerEvent::Metadata` et `Presented` ne réinitialisaient pas `workspace.player_error`. Une source finalement chargée ne pouvait donc pas effacer son erreur transitoire.

La troncature Windows par `WSAEWOULDBLOCK` identifiée le 3 novembre a déjà un correctif serveur dans le code local (socket accepté bloquant, délai d’écriture borné et reprise des lectures interrompues). Les mesures HTTP de cette session confirment un transfert complet sur le processus actif. Elles ne révèlent pas la raison précise de la première attente de 15,66 s.

## Correction appliquée

- L’attente d’événement utilise maintenant un délai d’inactivité de 45 s. Chaque événement `progress` le réarme; les états `loadedmetadata` et `loadeddata` sont aussi revérifiés avant l’attente et à l’échéance. Une erreur reste visible si aucune progression ni état prêt ne survient pendant le délai.
- Un événement `Metadata` ou `Presented` du lecteur courant efface l’erreur précédente, pour que l’interface reflète la reprise effective.

## Prévention et validation

Surveiller la progression média plutôt que d’appliquer une limite absolue au démarrage d’une source. Conserver des diagnostics de requête qui ne consignent pas le jeton privé si une nouvelle panne se reproduit; sans journal HTTP, distinguer réponse tronquée, annulation et lenteur reste impossible.

Les vérifications réalisées sont la capture native, les probes HTTP rapide et limitée, FFprobe, l’inspection CDP de l’état vidéo, `node --check`, `rustfmt --check` et les contrôles de whitespace. Aucune suite de tests n’a été exécutée pour cette correction. `Build-AgentUpdate.mjs` a échoué après son délai Cargo de 1 800 s; il n’a donc pas publié de bundle et le binaire ouvert n’a pas été remplacé ni relancé. Un bail Cargo distinct avec `gui-diagnostics` a démarré après l’échec; il a été laissé intact.
