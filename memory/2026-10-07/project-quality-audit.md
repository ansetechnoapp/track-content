# Audit transversal qualité du dépôt

## Contexte

Le 7 octobre 2026, après la priorité initiale donnée au Desktop Rust, une revue statique a couvert les surfaces web `/tools`, Redux/RTK Query, les API de production, D1/Drizzle, le runner des scripts, les tâches Vectorize et le packaging Desktop. Les audits de structure, d’erreurs, de bonnes pratiques et des surfaces web/automatisation ont été répartis entre agents puis relus dans le dépôt partagé.

## Faits observés

- `/tools` passe par `app/tools/page.tsx` vers `UnifiedStudioShell` (environ 1 503 lignes), qui combine navigation, contexte de projet/CapCut et rendu de 18 outils. `/studio` redirige vers `/tools`.
- L’état de production traverse Redux, des stores navigateur avec reprise hors ligne, des routes API et D1. Des contrats existants protègent l’isolation par propriétaire/projet, les révisions et l’idempotence; ils constituent des contraintes de refactor.
- Le POST `app/api/agent-scripts/route.ts` est protégé par l’origine et la session. Le runner HTTP appelle `startAgentScript` sans appliquer `agentScriptNeedsHumanApproval`; `startAgentScript` vérifie toutefois toute approbation `desktopApprovalOnly`. Le CLI appelle le garde général avant de démarrer. Le bouton `/tools` démarre directement après le clic explicite de l’utilisateur. Il s’agit d’une différence entre parcours Web, CLI et Desktop à clarifier, pas d’une absence d’authentification.
- Dans `tools/agent-script-runner.mjs`, `executeRun` marque le run `running`, puis attend `persistRun` avant d’entrer dans son `try/finally`. Le lancement est détaché par `void executeRun(...)`. Si cette sauvegarde échoue, le rejet n’est pas traité par le bloc prévu et le run peut rester actif en mémoire. `waitForRun` dans le CLI n’a pas de borne de temps.
- `app/server/content-production-project-service.ts` crée/ajuste le schéma au runtime. `ensureSchema` appelle aussi `repairCapCutLinks`, qui peut réécrire les JSON de projets, archiver des doublons et vider certaines références de comparaison lors du premier accès. `content_media_projection` existe dans `db/schema.ts`; aucune entrée correspondante n’a été trouvée dans les migrations `drizzle/*.sql` lors de la recherche statique.
- `tools/vectorize-service.mjs` chaîne les sauvegardes sur une promesse globale sans reprise après rejet, écrit directement le JSON du job et convertit toute erreur de lecture ou de décodage en valeur absente.
- `native/track-content-desktop/packaging/README.md` décrit `%LOCALAPPDATA%\TrackContent\Desktop` comme fallback; `native/track-content-desktop/src/desktop_data.rs` résout le profil partagé sous `%USERPROFILE%\.track-content\TrackContent\Desktop`. Le smoke décrit dans le README ne couvre pas encore `import-d1-apply`.

## Causes confirmées et limites

Les écarts runner viennent de contrôles appliqués à des frontières différentes et d’une sauvegarde placée hors de la zone de récupération. Les réparations D1 sont appelées par l’initialisation lazy du service, qui est elle-même utilisée par les méthodes de lecture. Vectorize réduit les erreurs de stockage à un résultat « absent » et n’isole pas les rejets de sa chaîne. La documentation packaging reflète une ancienne résolution de profil.

Ces constats établissent des chemins de code à risque; ils ne prouvent pas qu’une panne de persistance, une réparation inattendue ou un contournement a eu lieu en production. Le clic explicite dans `/tools` et la session authentifiée sont des contrôles existants; la règle d’autorisation attendue entre Web, CLI et Desktop doit être formalisée avant de centraliser ou de restreindre les lancements.

## Résolution et ordre retenu

Aucune donnée de projet, D1 ou CapCut n’a été modifiée. L’audit est consigné dans la [référence de réforme](../../native/track-content-desktop/docs/rust-quality-reform.md), qui place ensuite la déconcentration Rust de `app.rs`, puis les frontières de stockage et les contrats d’erreur. Les sujets web/ops sont conservés comme lots ordonnés :

1. runner : fixer la reprise d’état après échec de persistance et borner l’attente CLI; documenter et tester les autorisations Web/CLI/Desktop par classe;
2. D1/Drizzle : comparer les trois représentations du schéma et déplacer la réparation métier hors de l’initialisation de lecture, avec une migration explicite et une preuve sur fixtures;
3. Vectorize : rendre l’écriture atomique, récupérer la chaîne après erreur et différencier fichier absent/corrompu/illisible;
4. packaging : aligner le chemin du profil et étendre le smoke à `import-d1-apply` sur une base temporaire.

La route `/tools`, les propriétaires, l’isolation `projectId`, les approbations Desktop et les résultats vocaux `pending` sont des invariants de conception pendant ces travaux. `/studio` ne reçoit aucune nouvelle fonctionnalité.

## Prévention

Pour chaque route d’exécution, tester l’autorité qui l’appelle, le propriétaire et le projet; ne pas inférer qu’un même script dispose de la même autorisation dans le CLI, le Web et Desktop. Toute tâche asynchrone détachée doit traiter les erreurs de sauvegarde dans son cycle de vie et exposer un état terminal ou une reprise documentée. Une lecture ne doit pas effectuer implicitement de réparation métier. Les chemins de données du packaging doivent provenir de la résolution partagée du runtime.

## Validation

- Relecture statique des routes, composants, services et registres cités; l’audit automation et web a été effectué en lecture seule.
- Aucune suite de tests web ou de packaging n’a été lancée dans ce lot d’audit; aucun service D1/CapCut ni commande de registre projet n’a été appelé.
- Les validations Rust et le lot de code L1 figurent dans [le compte rendu Rust](rust-quality-reform.md). Le total du crate est passé de 75 673 lignes avant L1 à 75 784 après L1.

## Limites / risques

Le schéma D1 en production, ses éventuelles modifications opérées hors des migrations locales et le comportement d’un échec d’écriture Vectorize n’ont pas été observés sur un service réel. Les audits de code ne valident ni l’aspect visuel de `/tools`, ni un clic réel, ni la parité D1/SQLite/CapCut.
