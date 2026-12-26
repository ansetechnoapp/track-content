# Navigateur : onglets perdus et refus sans raison — 26 décembre 2026

Trouvé pendant le câblage des lots C1 à C2b. Le détail et les 41 défauts sont dans [le rapport local](../../native/track-content-desktop/docs/multiplatform-cockpit-evolution/ALL-C-LOTS-LOCAL-REPORT.md). Rien n’était commité à l’écriture de cette note.

## Faits observés

Dans une vraie fenêtre, avec des données isolées :

- Trois onglets enregistrés, un seul restant après une page demandée avant la première ouverture du Navigateur.
- Tout refus arrivait à l’agent sous la même phrase, « La commande navigateur Desktop a échoué », sans la raison.
- `--session` depuis un navigateur utilisé à la main se refusait lui-même.
- Une page demandée pendant le démarrage arrêtait tout le navigateur : « Index de restauration CEF dupliqué ou inattendu ».
- Le lecteur officiel TikTok restait noir. Sa requête recevait HTTP 429, « request quota exceeded ».

## Cause

- La page demandée s’ajoutait aux onglets en mémoire, vides tant que le fichier des onglets enregistrés n’avait pas été lu. Cette liste incomplète était ensuite enregistrée.
- Le logiciel range la raison en texte dans `result.error`; la CLI lisait `result.error.message`.
- Passer en mode agent redémarre le moteur et verrouille les onglets, donc la demande suivante était refusée.
- La page partait vers le moteur avant la fin de la restauration.
- TikTok limite son lecteur par domaine. Il l’annonce par `onPlayerError`, que l’interface n’écoutait pas.

Les quatre premières causes étaient déjà dans `main`.

## Résolution

- `sites/flow_browser/page_recovery.rs` : les onglets enregistrés sont lus d’abord, puis la page demandée les suit. Pendant un redémarrage, elle rejoint les onglets à rouvrir.
- `browser_agent_cli.rs` : la raison du logiciel est transmise telle quelle.
- `CreatorsVideoPlayerModal.svelte` : la raison s’affiche avec un bouton « Réessayer ».

## Prévention

- Essayer toute commande qui ouvre une page dans trois états : navigateur jamais ouvert, en démarrage, utilisé à la main. Compter les onglets avant et après.
- Faire ces essais dans une vraie fenêtre : `pnpm run desktop:e2e` utilise un Edge sans fenêtre et ne démarre pas le moteur CEF.
- Un cadre noir n’est pas une réponse : écouter l’erreur du lecteur externe et l’écrire à l’écran.

## Validation

- Vraie fenêtre : 4 onglets enregistrés + 1 demandé donnent 5 onglets; 9 + 1 donnent 10, chacun dans sa session.
- Porte de maintenance 6/6 PASS, 0 FAIL, 0 WARN; `pnpm run desktop:e2e` 38/38.
