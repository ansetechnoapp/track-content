# Fiabilisation du gestionnaire de scripts et des rendus — 30 septembre 2026

## Contexte

- Audit de l’organisation des scripts agents, des commandes `pnpm`, des rendus Remotion et des budgets RAM/CPU de Track Content.
- Le dépôt possédait déjà `scripts/` comme porte d’entrée, le registre `tools/agent-script-registry.mjs`, le gestionnaire d’exécution et le scheduler partagé.

## Symptôme observé

- L’interface du gestionnaire interroge l’historique toutes les deux secondes. Chaque lecture relisait les fichiers puis remplaçait l’objet de tâche en mémoire.
- Les prototypes `render-mocap-stickman.mjs`, `render-stickman-demo.mjs` et `render-vectorization-test.mjs`, ainsi que le worker `vectorize-render-job.mjs`, lançaient Remotion sans demander leur propre bail partagé.
- `pnpm run voice:kokoro-fr` lançait directement Python et contournait le scheduler, bien que la tâche Kokoro soit disponible dans le registre.
- `scripts:doctor` vérifiait les contrats entre registres, mais pas l’existence des chemins statiques ni la présence du scheduler auprès des appels Remotion.

## Cause confirmée

- `listRuns()` appelait `hydrateRun()` sur les snapshots actifs et réécrivait la valeur du cache. Le contrôleur détenu par la tâche en cours disparaissait alors de la valeur que `cancelAgentScript()` relisait; une actualisation pouvait afficher un échec fictif et faire perdre l’annulation.
- Les entrées de rendu sans budget explicite dépendaient des valeurs par défaut; certains exécutables de démonstration n’avaient aucune intégration du scheduler.
- La commande package de Kokoro n’empruntait pas le gestionnaire, qui est le point d’entrée capable de partager un bail avec le processus Python.

## Résolution

- Le cache d’exécution est maintenant cloisonné par empreinte du propriétaire, projet et identifiant. `preferCachedRun()` conserve la tâche vivante et son contrôleur d’annulation, ainsi qu’un état terminal en mémoire plus récent qu’un fichier lu pendant une écriture.
- Les rendus Remotion des prototypes et du worker de vectorisation prennent un bail partagé; les appels FFmpeg/Python concernés héritent de l’environnement de bail. Les routes Motion prennent aussi un bail lors du bundling et du rendu.
- `voice:kokoro-fr` passe maintenant par `agent-script-manager`. Le script Python refuse un lancement direct sans bail Kokoro d’au moins 2048 Mio, deux threads et le verrou déclaré.
- Les entrées de rendu inscrites déclarent explicitement RAM, CPU et verrou. `scripts:doctor` vérifie les chemins de commandes présents dans `package.json` et le registre, les budgets de rendu, les appels Remotion sans bail et les scripts Kokoro sans exigence de bail.
- `scripts/README.md` distingue le guide et les raccourcis des implémentations dans `tools/`, et identifie les rendus stickman/vectorisation comme prototypes à sorties fixes.
- L’audit transversal a trouvé `tools/setup-kdenlive.ps1`, script d’installation non référencé par `package.json` ni le registre. Il a été supprimé; `scripts:doctor` échoue désormais si ce point d’entrée interdit réapparaît.
- Les raccourcis package des écritures de timeline (assemblage, overlay, découpe et retrait) passent maintenant par `agent-script-manager`, avec les précontrôles séparés des opérations `*-apply` et le verrou partagé `capcut-write`.

## Prévention

- Toute nouvelle commande agent reste déclarée dans `tools/agent-script-registry.mjs`; les alias fréquents pointent vers un identifiant du registre au lieu de recopier les arguments.
- Tout point d’entrée Remotion ou d’inférence lourde doit acquérir ou exiger un bail partagé et transmettre son environnement aux processus enfants.
- Un script rendu doit déclarer ses estimations `memoryMiB`, `cpuThreads` et ses verrous dans le registre. Ces valeurs pilotent l’admission; elles ne représentent pas un pic mesuré et ne constituent pas une limite matérielle stricte.
- Les points d’entrée opérationnels interdits doivent être supprimés, puis couverts par le doctor afin qu’un script orphelin ne contourne pas le catalogue.
- Toute écriture CapCut lancée par agent doit passer par le registre pour partager le verrou `capcut-write`; les commandes directes d’assemblage exposées dans `package.json` ne doivent pas contourner le scheduler.
- Conserver les prototypes dans `tools/` tant qu’ils restent utiles, mais ne pas les présenter comme des recettes génériques de production.

## Validation

- Première validation après le retrait de l’installateur : `pnpm run scripts:doctor` confirme 29 scripts agents, 5 raccourcis, 45 commandes `pnpm`; chemins présents et budgets/contrats valides.
- Les six raccourcis CapCut réorientés vers le gestionnaire (production, overlay, découpe et retrait) ont passé leurs prévisualisations `--dry-run`; les prévisualisations confirment 512 Mio / 1 thread et le verrou `capcut-write` pour les écritures. Le doctor passe avec 29 scripts agents, 5 raccourcis et 47 commandes `pnpm`.
- `node --test tests/agent-script-manager-contract.test.mjs` : 5/5, dont les états vivants, terminaux récents et reprise après redémarrage.
- Syntaxe Node vérifiée pour les modules modifiés; l’AST du script Python Kokoro se parse.
- `pnpm run voice:kokoro-fr -- ... --dry-run` résout les chemins, les paramètres facultatifs et réserve sur le plan 2048 Mio / 2 threads sans lancer le modèle.
- Un relevé du scheduler montrait environ 17 270 Mio libres, une réserve configurée de 8 192 Mio, un plafond de 4 threads et aucun bail actif. Ce relevé est ponctuel.

## Limites / risques

- Aucun rendu complet n’a été lancé et aucun pic RAM n’a été mesuré. Le scheduler admet les tâches à partir d’estimations et de la mémoire libre observée; il n’impose pas de plafond mémoire dur aux processus enfants.
- Aucun projet CapCut n’a été exporté. `nativeExactEngineReady()` reste volontairement à `false` dans `tools/capcut-export-service.mjs`; la chaîne exacte d’export CapCut exige encore une intégration native vérifiable et une démonstration sur un projet choisi.
- Les journaux des exécutions restent persistants; l’interface n’affiche qu’au plus 60 par projet, sans purge automatique.
