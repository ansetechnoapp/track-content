# Parité du registre projets entre project/, /tools et Desktop

## Contexte

Le 4 octobre 2026, l’utilisateur a défini `project/` comme base commune des identités projet. Il exige le même nombre de projets dans le natif et `/tools`, des contrôles répétés et la mise à jour des vues quand le registre change. Les comptes à zéro décrits ci-dessous sont l’état initial avant la projection livrée en addendum, pas l’état actuel.

## Symptôme observé

- `project/` contient sept dossiers numériques (`00000001` à `00000007`); `Index.md` contient sept entrées.
- La session locale `/tools` a confirmé le protocole Desktop attendu et D1 prête. Studio/D1 contient sept projets : six actifs et un archivé.
- Le service CapCut local du dépôt a répondu avec son identité et ses capacités attendues; son inventaire contient 25 brouillons. Six des sept `draftId` du registre y sont présents; le projet archivé peut avoir perdu son brouillon.
- SQLite Desktop, dans `%LOCALAPPDATA%\TrackContent\Desktop\track-content.db`, contient zéro projet; le cache `%LOCALAPPDATA%\TrackContent\Desktop\project-dossiers` contient zéro dossier.
- L’audit `pnpm run project:dossiers -- audit` échoue sur deux écarts : le nom CapCut de `00000003` ne correspond pas à Studio/Info, et les vues générées d’`Index.md` sont obsolètes.
- Pour `00000003`, `draft_meta_info.json` et le service CapCut exposent `Maison-dans-la-foret-1790276683027-1aabcea7`; `draft_content.json.name`, Studio et `Info.md` exposent `Maison dans la forêt`. La cause et le nom visible dans l’interface CapCut n’ont pas été établis.

## Cause confirmée

Le code a deux parcours de création : `project-dossier-manager` écrit la paire web et le registre du dépôt; `desktop.project-dossier-create` écrit séparément dans SQLite et le cache Dossiers AppData, sans D1 ni dossier source. L’import D1 et l’import documentaire vers Desktop sont deux étapes distinctes. Il n’existe pas de révision partagée, de reçu d’import commun ou de coordinateur de commit. Le profil Desktop actuel est donc vide malgré les sept projets source.

Le conflit de nom CapCut est confirmé dans les données lues. La raison de sa différence avec le nom de la timeline n’est pas confirmée; aucun renommage automatique n’a été tenté.

Une erreur de conception a ensuite été détectée dans une proposition de synchronisation Desktop : le constructeur de `TrackContentApp` appelait `sync_workspace()`, puis `update()` le rappelait toutes les 30 secondes. Cette fonction appelait `Database::apply_d1_import` et copiait donc des projets métier D1 dans SQLite sans aperçu/confirmation dans l’écran, sans bail du scheduler et sans comparer le nom CapCut réellement observé. Son précontrôle ne vérifiait que l’étiquette CapCut stockée dans D1; cela ne détectait pas le conflit d’inventaire de `00000003`. C’était une voie d’écriture trop large et insuffisamment vérifiée.

## Résolution

- Décision D08 du plan Desktop remplacée : `project/` porte l’identité canonique; D1 et SQLite restent autorités de leurs données métier et projections contrôlées de la liste de projets.
- Ajout de `tools/project-registry-audit.mjs`, commande read-only `pnpm run project:registry-audit`. Elle compare les dossiers et Index, les projets D1 et SQLite, les dossiers Desktop, les liaisons CapCut; elle vérifie aussi la session Tools, la santé du service CapCut et les racines de brouillons attendues.
- Ajout de cette vérification pré/post aux consignes racine et `project/AGENTS.md`; le plan cible précise le coordinateur, la reprise idempotente, le verrou partagé et les étapes de livraison.
- Le registre de scripts marque la création Desktop autonome historique comme suspendue pour les agents jusqu’à son raccordement au coordinateur commun. Les données source, D1, SQLite et CapCut n’ont pas été modifiées.
- Revue de robustesse de l’audit : une source `project/` illisible n’est plus remplacée par une liste vide pour comparer les projections; les erreurs de lecture filesystem deviennent `unavailable`, les comptes restent inconnus, et les IDs en double sont signalés avant tout rapprochement par `Map`.
- Le déclenchement `sync_workspace()` au démarrage et au polling a été retiré; le module d’écriture a été supprimé et remplacé par un résolveur de racine `project/` strictement read-only. `refresh_projects()` ne recharge que SQLite Desktop; les imports manuels D1 et Dossiers gardent leurs aperçus/empreintes/confirmations. Aucun import n’a été lancé pendant cette correction.
- Depuis l’écran natif **Projets**, le bouton **Créer un projet** ouvre dans la WebView le même assistant `/tools`; celui-ci demande maintenant le titre à l’étape 1 et ne présélectionne plus d’objectif. L’audit v3 normalise les comptes nullables, rejette un statut incohérent avec ses `findings`/`unavailable` et expose un `auditId` sans fabriquer de reçu de mutation.
- `requestErrorMessage()` gère les deux formes de 409 réellement renvoyées (`error` texte et `error.message`) afin de montrer le refus précis de l’API, sans exposer d’objet brut.

### Addendum — projection initiale d’identités du 4 octobre 2026

- Le script `project.registry-sync` est allowlisté pour la seule projection d’identités, sous le bail partagé et le verrou `project-registry-write`. Il prend deux snapshots cohérents de `project/`, Studio/D1 et CapCut, vérifie les IDs/titres exacts, calcule un SHA-256, écrit dans la table dédiée `project_registry` et relit les sept lignes. Il n’appelle pas `apply_d1_import` et ne modifie ni D1, ni les dossiers source, ni CapCut.
- La GUI lance cette synchronisation au démarrage puis toutes les 60 secondes. `projects sync` est la commande explicite; `projects list`, `projects show` et `agent context` rafraîchissent aussi avant de répondre. Le parcours CLI `projects list` a retourné les sept entrées canoniques.
- Reçu réel : 7 projets au total, 6 actifs et 1 archivé; 7 lignes insérées, 0 mises à jour et 2 liaisons non vérifiées. L’audit post-écriture compte 7 identités SQLite, 7 dossiers sous le pointeur canonique Desktop, et 7 projets Studio/D1. Ce compte « Dossiers Desktop: 7 » parcourt directement le `project/` du dépôt configuré dans SQLite; il ne signifie pas qu’il existe sept copies sous `%LOCALAPPDATA%\\TrackContent\\Desktop\\project-dossiers`.
- `00000003` est conservé avec `link_status=blocked`, car l’inventaire CapCut expose `Maison-dans-la-foret-1790276683027-1aabcea7` tandis que le registre indique `Maison dans la forêt`. `00000004` est conservé avec `link_status=archived_unavailable`: son brouillon lié est absent, Studio confirme l’archive et l’absence est désormais documentée dans `Info.md` et `Index.md`. Aucun titre, ID ou brouillon de remplacement n’a été modifié ou créé.
- Les deux tentatives de préprojection se sont arrêtées avant l’appel natif et avant toute écriture SQLite. La cause confirmée est la redirection AppX de Windows : `realpath(dataRoot)` retourne l’alias `AppData\\Local\\TrackContent\\Desktop`, mais `realpath(dataRoot\\agent-inputs)` aboutit à `AppData\\Local\\Packages\\OpenAI.Codex_*\\LocalCache\\Local\\TrackContent\\Desktop\\agent-inputs`. La vérification a été restreinte au sous-dossier fixe `agent-inputs`, refuse un lien symbolique ordinaire et n’accepte que ce chemin réel AppX autorisé ou le chemin direct; le temporaire est contrôlé sous le vrai parent résolu.
- `native_business_available=false` pour les sept projets : les identités sont présentes et visibles, mais leurs révisions, historiques et artefacts métier ne sont pas importés dans SQLite. Le code n’invente pas de révision ni d’activation métier.
- Une revue du chemin d’écriture a trouvé que la vérification SQLite relisait les lignes après le commit; une erreur de lecture à ce moment pouvait annoncer un échec alors que l’écriture était déjà validée. La vérification de l’ensemble des identités, statuts et empreintes se fait maintenant dans la transaction avant son commit; une divergence provoque ainsi un rollback au lieu d’un faux échec post-commit.
- La revue statique du coordinateur a confirmé deux ambiguïtés possibles, sans les provoquer sur une exécution réelle : une panne de l’audit post-écriture était remontée après commit sans dire que la projection restait appliquée, et un échec de `rm` dans `finally` pouvait masquer la cause initiale. Les erreurs du synchroniseur distinguent maintenant le refus avant application d’un audit post-écriture indisponible après reçu validé; le message post-écriture indique que la projection reste commitée et rejouable. Un échec de suppression du dossier temporaire est ajouté à l’erreur d’origine, sans la remplacer; après projection réussie, le message indique que la projection a déjà été appliquée.

## Prévention

À chaque tâche d’agent qui consulte ou modifie des projets, exécuter `pnpm run project:registry-audit` au début et après une mutation d’identité, de liaison ou d’archive. Un échec ou un service hors ligne signifie divergence/non-vérifié : ne pas annoncer la parité ni créer une autre identité. Régénérer `Index.md` seulement après correction des écarts d’identité par un chemin autorisé.

L’état initial décrit dans le corps du compte rendu ne doit pas être lu comme l’état courant : la projection initiale d’identités est maintenant implémentée et vérifiée. Le coordinateur de mutation partagée pour la création, l’archivage, le renommage et les changements de liaison n’est toujours pas livré; ces mutations restent refusées lorsque la parité n’est pas vérifiable. `/tools` et D1 continuent d’utiliser leurs autorités métier propres.

Le parcours de création Desktop compréhensible et son intégration au coordinateur sont détaillés dans `native/track-content-desktop/docs/native-project-creation-ux-plan.md`. Il distingue le compte canonique des projections en reprise et formalise les états du journal de saga (`pending`, `running`, `partially_applied`, `committed`, `needs_resolution`).

## Validation

- Avant la projection initiale, `pnpm run project:registry-audit` retournait volontairement le code 1 avec 7 source, 7 index, 0 SQLite Desktop et 7 Studio (6 actifs/1 archivé); l’inventaire contenait 25 brouillons CapCut et le conflit de nom `00000003`.
- Avant projection, après le correctif de robustesse de l’audit, `node --check tools/project-registry-audit.mjs` réussissait et l’audit read-only confirmait encore 0 identité SQLite; aucun import, renommage ni écriture n’avait été fait à cette étape.
- `pnpm run project:dossiers -- audit` retourne le code 1 avec le conflit CapCut `00000003` et les vues `Index.md` obsolètes.
- La nouvelle voie qui aurait importé automatiquement D1 dans SQLite au démarrage a été inspectée puis débranchée avant exécution dans cette tâche. Le binaire Desktop n’a pas été lancé par cet agent; l’audit de départ comptait toujours 0 projet dans SQLite.
- Les contrôles des services ont confirmé l’instance web locale `track-content-web-dev`, la D1 prête, le serveur CapCut attendu exécuté depuis le dépôt et l’inventaire dans les racines CapCut configurées.
- Les requêtes PowerShell de contrôle étaient en lecture seule. Deux premières formes ont échoué sur une syntaxe de pipeline après une boucle; elles ont été reformulées en stockage préalable des résultats, sans effet sur les données.
- Après l’ajout de la vérification transactionnelle, `cargo build --locked --offline` réussit sous le scheduler avec le verrou Cargo dédié; trois avertissements `dead_code` préexistants restent dans les dossiers et la création native suspendue. Aucun avertissement de sérialiseur projet inutilisé ne reste.
- Après formatage ciblé de `storage.rs` et `agent_cli.rs`, `rustfmt --check --edition 2024` passe sur ces deux fichiers et `project_registry_sync.rs`.
- `node --check` réussit pour les scripts audit, gestionnaire et synchronisation. Le plan allowlisté `project.registry-sync` expose le verrou et les ressources attendus.
- Le CLI compilé `projects sync` a retourné le reçu `project_count=7`, `active_projects=6`, `archived_projects=1`, `rows_inserted=7`, `rows_updated=0`, `blocked_links=2`. Après recompilation, `projects list` a renvoyé les sept identités avec clés snake_case, les comptes 6/1, `00000003=blocked`, `00000004=archived_unavailable` et `native_business_available=false`.
- Les deux schémas JSON agent et les scripts Node d’audit/synchronisation/registre passent leur analyse syntaxique; les fichiers JSON sont parseables. Après la correction des frontières d’erreur du synchroniseur, `node --check tools/project-registry-sync.mjs` et `git diff --check -- tools/project-registry-sync.mjs` réussissent. La synchronisation n’a pas été relancée après cette correction de rapport d’erreur.
- `pnpm run project:registry-audit` après la projection donne 7 dossiers à la racine canonique configurée, 7 lignes SQLite (6 actifs/1 archivé), 7 Studio (6 actifs/1 archivé), et garde deux findings CapCut : discordance de titre du draft de `00000003` et son finding dérivé SQLite. L’audit reste en code 1 / statut `divergent`; aucune parité globale n’est annoncée.

## Limites / risques

L’audit détecte mais ne répare pas les écarts CapCut. Il conserve l’identité de `00000003` visible tout en bloquant sa liaison. `00000004` demeure compté comme archive avec un brouillon indisponible documenté. L’audit « Dossiers Desktop: 7 » suit le chemin canonique configuré vers le dossier source; le cache documentaire `%LOCALAPPDATA%\\TrackContent\\Desktop\\project-dossiers` et les copies de documents ne sont pas alimentés par cette projection. Les sept objets portent `native_business_available=false`; les outils exigeant des révisions métier locales restent indisponibles tant qu’un chemin distinct et contrôlé n’est pas défini. La mutation générale cross-surface reste à implémenter.
