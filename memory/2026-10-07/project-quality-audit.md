# Audit transversal qualité du dépôt

## Contexte

Le 7 octobre 2026, après la priorité initiale donnée au Desktop Rust, une revue statique a couvert les surfaces web `/tools`, Redux/RTK Query, les API de production, D1/Drizzle, le runner des scripts, les tâches Vectorize et le packaging Desktop. Les audits de structure, d’erreurs, de bonnes pratiques et des surfaces web/automatisation ont été répartis entre agents puis relus dans le dépôt partagé.

## Faits observés

- `/tools` passe par `app/tools/page.tsx` vers `UnifiedStudioShell` (environ 1 503 lignes), qui combine navigation, contexte de projet/CapCut et rendu de 18 outils. `/studio` redirige vers `/tools`.
- L’état de production traverse Redux, des stores navigateur avec reprise hors ligne, des routes API et D1. Des contrats existants protègent l’isolation par propriétaire/projet, les révisions et l’idempotence; ils constituent des contraintes de refactor.
- Le POST `app/api/agent-scripts/route.ts` est protégé par l’origine et la session. Le runner HTTP n’applique pas le garde CLI général; il vérifie néanmoins toute approbation `desktopApprovalOnly`. Le CLI bloque les écritures/rendus soumis à approbation; Desktop affiche le plan et consomme un reçu lié aux entrées. La décision L10 traite un clic explicite dans `/tools`, sous session authentifiée et projet détenu, comme le démarrage humain des scripts compatibles Web. Les scripts Desktop-only restent soumis au reçu Desktop.
- Dans `tools/agent-script-runner.mjs`, la sauvegarde initiale de l’état `running` était hors du `try/finally` alors que le lancement était détaché; un échec pouvait laisser un run actif sans état durable. L’attente CLI était sans borne. Le lot L10 a déplacé la sauvegarde dans le cycle de vie géré, ajouté persistance sérialisée/atomique avec reprise d’erreur, et introduit une attente bornée plus une commande `status`. La première correction d’attente ne libérait pas le shell, car le processus CLI possédait toujours le processus de commande et ses pipes; L10 délègue maintenant l’exécution à un worker Node détaché, persistant et propriétaire du PID, et recharge les snapshots entre processus.
- Quatre anciennes commandes CapCut d’écriture/export acceptaient un chemin ou manifeste arbitraire sans vérifier la liaison canonique `projectId`/`draftId`. Le pont Desktop les masquait déjà; L10 les désactive désormais dans le registre pour les surfaces Web, CLI et Desktop jusqu’à l’ajout du contrôle d’identité.
- `app/server/content-production-project-service.ts` crée/ajuste le schéma au runtime. `ensureSchema` appelle aussi `repairCapCutLinks`, qui peut réécrire les JSON de projets, archiver des doublons et vider certaines références de comparaison lors du premier accès. `content_media_projection` existe dans `db/schema.ts`; aucune entrée correspondante n’a été trouvée dans les migrations `drizzle/*.sql` lors de la recherche statique.
- `tools/vectorize-service.mjs` chaîne les sauvegardes sur une promesse globale sans reprise après rejet, écrit directement le JSON du job et convertit toute erreur de lecture ou de décodage en valeur absente.
- `native/track-content-desktop/packaging/README.md` décrit `%LOCALAPPDATA%\TrackContent\Desktop` comme fallback; `native/track-content-desktop/src/desktop_data.rs` résout le profil partagé sous `%USERPROFILE%\.track-content\TrackContent\Desktop`. Le smoke décrit dans le README ne couvre pas encore `import-d1-apply`.

## Causes confirmées et limites

Les écarts runner viennent de contrôles appliqués à des frontières différentes et d’une sauvegarde placée hors de la zone de récupération. Les réparations D1 sont appelées par l’initialisation lazy du service, qui est elle-même utilisée par les méthodes de lecture. Vectorize réduit les erreurs de stockage à un résultat « absent » et n’isole pas les rejets de sa chaîne. La documentation packaging reflète une ancienne résolution de profil.

Ces constats établissent des chemins de code à risque; ils ne prouvent pas qu’une panne de persistance, une réparation inattendue ou un contournement a eu lieu en production. La matrice retenue distingue désormais le démarrage utilisateur Web, le garde CLI, les reçus Desktop et les deux exceptions explicites. Les scripts sans identité CapCut canonique restent bloqués plutôt que d’hériter de l’autorité du clic Web ou du reçu Desktop.

## Résolution et ordre retenu

Aucune donnée de projet, D1 ou brouillon CapCut n’a été modifiée. L’audit est consigné dans la [référence de réforme](../../native/track-content-desktop/docs/rust-quality-reform.md). Après les lots Rust, les sujets web/ops sont ordonnés par dépendance et risque :

1. runner — L10 terminé : protéger le cycle de vie des runs, borner l’attente CLI, documenter/tester les autorisations et bloquer les anciens scripts CapCut non liés;
2. D1/Drizzle : comparer les représentations du schéma, séparer migrations et réparations métier, avec une preuve sur fixtures;
3. Vectorize : rendre l’écriture atomique, récupérer la chaîne après erreur et différencier fichier absent/corrompu/illisible;
4. packaging : aligner le chemin du profil et étendre le smoke à `import-d1-apply` sur une base temporaire;
5. registre projet et CapCut : vérifier la parité canonique, le gestionnaire de dossiers, la liaison stricte `projectId`/`draftId`, les sauvegardes et surfaces de revue.

La route `/tools`, les propriétaires, l’isolation `projectId`, les approbations Desktop et les résultats vocaux `pending` sont des invariants de conception pendant ces travaux. `/studio` ne reçoit aucune nouvelle fonctionnalité.

## Prévention

Pour chaque route d’exécution, tester l’autorité qui l’appelle, le propriétaire et le projet; ne pas inférer qu’un même script dispose de la même autorisation dans le CLI, le Web et Desktop. Toute tâche asynchrone détachée doit traiter les erreurs de sauvegarde dans son cycle de vie et exposer un état terminal ou une reprise documentée. Une lecture ne doit pas effectuer implicitement de réparation métier. Les chemins de données du packaging doivent provenir de la résolution partagée du runtime.

## Validation

- Relecture statique des routes, composants, services et registres cités; l’audit automation et web a été effectué en lecture seule.
- L’audit initial était en lecture seule. Le lot runner L10 a ensuite exécuté 38 tests ciblés, ESLint, `git diff --check` et une revue indépendante finale; les tests confirment l’achèvement d’un aperçu dans un dossier temporaire, la lecture interprocessus, la sortie du parent avant la fin d’un worker fixture et l’absence de réécriture d’un snapshot lors d’une annulation distante. Une demande d’annulation arrivée après la terminalisation peut laisser un marqueur `.cancel` orphelin sans altérer le statut. Ces contrôles couvrent les chemins locaux et contrats, sans test de bout en bout de l’interface Web/Desktop. Aucun service D1, projet de production ni brouillon CapCut n’a été appelé.
- Les validations Rust et le lot de code L1 figurent dans [le compte rendu Rust](rust-quality-reform.md). Le total du crate est passé de 75 673 lignes avant L1 à 75 784 après L1.

## Limites / risques

Le schéma D1 en production, ses éventuelles modifications opérées hors des migrations locales et le comportement d’un échec d’écriture Vectorize n’ont pas été observés sur un service réel. Les audits de code ne valident ni l’aspect visuel de `/tools`, ni un clic réel, ni la parité D1/SQLite/CapCut.
