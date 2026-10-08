# L11 — Persistance D1 et parité Drizzle

## Contexte

Le 7 octobre 2026, comparaison en lecture seule de `db/schema.ts`, des migrations Drizzle et du DDL exécuté par `app/server/content-production-project-service.ts`. L’objectif était de versionner le schéma manquant, retirer les réparations métier des parcours de lecture et rendre les erreurs de données historiques explicites.

## Symptômes observés

- `content_media_projection` et `research_queries.platform` existaient dans le schéma/runtime sans migration Drizzle correspondante.
- Le bootstrap du service exécutait `repairCapCutLinks()`, qui pouvait normaliser et réécrire les projets lors d’une lecture, notamment sans contrôle de révision.
- Les index uniques requis étaient installés au bootstrap et des erreurs `ALTER TABLE` étaient ignorées sans confirmer que la colonne attendue existait.
- Une erreur de JSON persisté pouvait être classée comme erreur de syntaxe du corps de requête au lieu d’un défaut interne.

## Cause confirmée

Le schéma D1 avait évolué à la fois dans le DDL runtime et `db/schema.ts`, sans historique versionné complet. Le chemin de bootstrap mélangeait préparation structurelle et réparation de données métier. En outre, Drizzle Kit 0.31.10 a produit du SQL SQLite mal formé pour certains index d’expression `json_extract`; la génération seule ne constituait donc pas une validation.

## Résolution

- Ajout de la migration `drizzle/0005_l11_schema_parity.sql`, du snapshot/journal Drizzle et d’un guide de précontrôle. Elle ajoute `research_queries.platform`, la projection média et les index uniques partiels.
- La migration suppose exactement l’état de registre `0004`; elle échoue fermement si la colonne `platform` ou la table de projection existent déjà, et les index sont posés avant les ajouts afin qu’un doublon arrête le lot.
- Les lectures `get`, `list` et `listMedia` ne réparent ni ne réécrivent les JSON de projet. La préparation des index d’identité est déplacée au chemin `save`, après vérification du JSON stocké.
- Les doublons historiques, JSON persistés invalides et échecs de schéma sont communiqués sans réécriture des projets. Une erreur d’`ALTER` n’est tolérée que si l’inspection confirme que la colonne attendue est déjà présente.
- La mémoire permanente distingue les pratiques générales de migration des décisions Track Content : [règles d’application web, D1 et Drizzle](../agents/06-application-web.md), [plan de réforme](../../native/track-content-desktop/docs/rust-quality-reform.md).

## Prévention

- Ne pas appliquer une migration distante avant d’avoir identifié la base canonique, consulté son registre d’application et inspecté `PRAGMA table_info`/les index concernés. Le dépôt ne révèle pas de cible D1 autoritative.
- Choisir un seul registre d’application par base (Wrangler `d1_migrations` ou Drizzle `__drizzle_migrations`); ne jamais appliquer les mêmes modifications via les deux chemins.
- Pour une cible à l’état 0004, lancer les contrôles d’invalidité JSON et de collisions de `drizzle/README.md` avant application. Les conflits exigent le parcours métier propriétaire; la migration ne répare pas les lignes.
- Après tout changement de schéma, vérifier le SQL généré et le tester sur SQLite local. Toute régénération des index `json_extract` de `0005` doit répéter la revue, car Drizzle Kit 0.31.10 émettait ici du SQL invalide.
- Les lectures ne déclenchent pas de réparation métier. Limite restante : `ensureSchema()` effectue encore le DDL structurel idempotent et la mise à jour de son historique au bootstrap.

## Validation

- `node --experimental-strip-types --test tests/production-workflow.test.mjs tests/content-media-projection.test.mjs tests/db-schema-migration.test.mjs` : 31/31 réussis, sur fixtures SQLite en mémoire.
- `pnpm exec eslint app/server/content-production-project-service.ts db/schema.ts tests/production-workflow.test.mjs tests/content-media-projection.test.mjs tests/db-schema-migration.test.mjs` : réussi.
- `pnpm run typecheck` : réussi.
- `git diff --check` sur les fichiers de code touchés : réussi.
- La migration entière a été exécutée dans le test SQLite; les scénarios de doublon, table legacy incomplète et échec tardif vérifient le rollback.

## Limites / risques

- Aucune base D1 réelle n’a été inspectée ni modifiée; aucun accès projet, CapCut ou registre de production n’a eu lieu.
- Le script SQL attend un état strict `0004`. La présence de `research_queries.platform` ou d’une table `content_media_projection` dans une cible doit d’abord être rapprochée de son histoire réelle.
- Le DDL structurel du bootstrap reste exécuté depuis les lectures. Seule la réparation des données métier est retirée.
- Les vérifications de migration sont des fixtures SQLite, pas une preuve de réussite sur un environnement D1 déployé.

## Sources

- [Cloudflare D1 migrations](https://developers.cloudflare.com/d1/reference/migrations/)
- [Cloudflare D1 local development](https://developers.cloudflare.com/d1/best-practices/local-development/)
- [Cloudflare D1 API et `batch()`](https://developers.cloudflare.com/d1/worker-api/d1-database/)
- [Wrangler D1 commands](https://developers.cloudflare.com/d1/wrangler-commands/)
- [Drizzle Kit generate](https://orm.drizzle.team/docs/drizzle-kit-generate)
- [Drizzle Kit migrate](https://orm.drizzle.team/docs/drizzle-kit-migrate)
- [Drizzle schema declaration](https://orm.drizzle.team/docs/sql-schema-declaration)
