# Drizzle migrations

`0005_l11_schema_parity.sql` advances the canonical schema after migrations
`0000` through `0004`. It adds `research_queries.platform`, the media projection,
and the partial unique indexes declared in `db/schema.ts`.

The repository does not identify an authoritative D1 migration target. Do not
apply this migration to a deployed database until its migration history and
current schema have been inspected. Runtime schema setup has historically added
some of these objects outside the Drizzle history. Migration `0005` expects the
database to be exactly at the `0004` ledger point: `research_queries.platform`
and `content_media_projection` must both be absent. SQLite does not support
`ALTER TABLE ... ADD COLUMN IF NOT EXISTS`; applying to a database where the
column already exists fails. The non-conditional `CREATE TABLE` also makes a
legacy projection table fail closed instead of silently skipping a missing
`segment_details` column. Inspect both `PRAGMA table_info` results and reconcile
the database history before applying if either object is already present. The
migration is not evidence that any D1 database has been upgraded.

Before creating the partial unique indexes, run the checks below against the
intended database. Any result from an invalid-JSON check or duplicate check
requires investigation through the owning application workflow; this migration
does not repair, archive, or rewrite rows. The index statements are first so a
duplicate conflict stops the migration before its additive table/column DDL.

```sql
PRAGMA table_info(research_queries);
PRAGMA table_info(content_media_projection);
SELECT name, sql FROM sqlite_master
WHERE type = 'index' AND name IN (
  'idx_content_ideas_owner_tree',
  'idx_production_origin',
  'idx_content_production_capcut_draft_owner',
  'idx_content_production_audacity_path_owner'
);

SELECT id, idea_json FROM content_ideas WHERE NOT json_valid(idea_json);
SELECT project_id, project_json FROM content_production_projects
WHERE NOT json_valid(project_json);

SELECT owner_user_id, json_extract(idea_json, '$.tree.ideaId') AS tree_id, COUNT(*) AS row_count
FROM content_ideas
WHERE json_extract(idea_json, '$.tree.ideaId') IS NOT NULL
GROUP BY owner_user_id, tree_id HAVING COUNT(*) > 1;

SELECT owner_user_id,
       json_extract(project_json, '$.origin.ideaId') AS idea_id,
       json_extract(project_json, '$.origin.variantId') AS variant_id,
       COUNT(*) AS row_count
FROM content_production_projects
WHERE json_extract(project_json, '$.origin.ideaId') IS NOT NULL
GROUP BY owner_user_id, idea_id, variant_id HAVING COUNT(*) > 1;

SELECT owner_user_id,
       json_extract(project_json, '$.capcutDrafts[0].draftId') AS draft_id,
       COUNT(*) AS row_count
FROM content_production_projects
WHERE json_extract(project_json, '$.capcutDrafts[0].draftId') IS NOT NULL
  AND json_extract(project_json, '$.capcutDrafts[0].draftId') != ''
GROUP BY owner_user_id, draft_id HAVING COUNT(*) > 1;

SELECT owner_user_id,
       json_extract(project_json, '$.audacityLink.projectPath') AS project_path,
       COUNT(*) AS row_count
FROM content_production_projects
WHERE json_extract(project_json, '$.audacityLink.projectPath') IS NOT NULL
  AND json_extract(project_json, '$.audacityLink.projectPath') != ''
GROUP BY owner_user_id, project_path HAVING COUNT(*) > 1;
```

Run the JSON validity checks before the `json_extract` duplicate checks. The
index definitions intentionally match the existing runtime expressions and
predicates. Drizzle Kit 0.31.10 emits malformed SQLite for these expression
indexes (it quotes fragments split at the `json_extract` comma), so the four
index statements in migration `0005` were corrected manually and exercised by
the in-memory SQLite fixture in `tests/db-schema-migration.test.mjs`. Do not
regenerate migration `0005` without repeating that review and fixture check.
