import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const migrations = [
  "0000_needy_grandmaster.sql",
  "0001_slippery_skreet.sql",
  "0002_abnormal_spencer_smythe.sql",
  "0003_wealthy_starbolt.sql",
  "0004_lonely_invisible_woman.sql",
  "0005_l11_schema_parity.sql",
].map((name) => readFileSync(new URL(`../drizzle/${name}`, import.meta.url), "utf8"));

const uniqueIndexNames = [
  "idx_content_ideas_owner_tree",
  "idx_production_origin",
  "idx_content_production_capcut_draft_owner",
  "idx_content_production_audacity_path_owner",
];

function applyMigration(database, source) {
  database.exec("BEGIN");
  try {
    for (const statement of source.split("--> statement-breakpoint")) {
      if (statement.trim()) database.exec(statement);
    }
    database.exec("COMMIT");
  } catch (error) {
    database.exec("ROLLBACK");
    throw error;
  }
}

function applyBeforeParity(database) {
  for (const migration of migrations.slice(0, 5)) applyMigration(database, migration);
}

function insertIdea(database, ideaId, ownerUserId = "owner-a") {
  database.prepare(`
    INSERT INTO content_ideas (owner_user_id, title, idea_json, created_at, updated_at)
    VALUES (?, 'idea', ?, '2026-10-07', '2026-10-07')
  `).run(ownerUserId, JSON.stringify(ideaId ? { tree: { ideaId } } : {}));
}

function insertProject(database, projectId, projectJson, ownerUserId = "owner-a") {
  database.prepare(`
    INSERT INTO content_production_projects
      (owner_user_id, project_id, title, project_json, created_at, updated_at)
    VALUES (?, ?, 'project', ?, '2026-10-07', '2026-10-07')
  `).run(ownerUserId, projectId, JSON.stringify(projectJson));
}

test("Drizzle 0000–0005 s’applique sur SQLite mémoire et installe les contraintes attendues", () => {
  const database = new DatabaseSync(":memory:");
  try {
    for (const migration of migrations) applyMigration(database, migration);

    const researchColumns = database.prepare("PRAGMA table_info(research_queries)").all();
    assert.ok(researchColumns.some((column) => column.name === "platform" && column.dflt_value === "'youtube'"));

    const projectionColumns = database.prepare("PRAGMA table_info(content_media_projection)").all();
    assert.deepEqual(
      projectionColumns.filter((column) => column.pk > 0).sort((a, b) => a.pk - b.pk).map((column) => column.name),
      ["owner_user_id", "project_id", "media_id"],
    );
    assert.ok(projectionColumns.some((column) => column.name === "segment_details"));

    const indexes = database.prepare(`
      SELECT name, sql FROM sqlite_master WHERE type = 'index'
    `).all();
    for (const name of uniqueIndexNames) {
      assert.ok(indexes.some((index) => index.name === name), `index absent: ${name}`);
    }
    assert.match(indexes.find((index) => index.name === "idx_content_ideas_owner_tree").sql, /WHERE json_extract\(`idea_json`, '\$\.tree\.ideaId'\) IS NOT NULL/i);

    insertIdea(database, "tree-1");
    assert.throws(() => insertIdea(database, "tree-1"), /UNIQUE constraint failed/);
    insertIdea(database, "tree-1", "owner-b");
    insertIdea(database, null);
    insertIdea(database, null);

    insertProject(database, "origin-1", { origin: { ideaId: "idea-1", variantId: "variant-1" } });
    assert.throws(
      () => insertProject(database, "origin-2", { origin: { ideaId: "idea-1", variantId: "variant-1" } }),
      /UNIQUE constraint failed/,
    );
    insertProject(database, "origin-3", { origin: { ideaId: "idea-1", variantId: "variant-1" } }, "owner-b");

    insertProject(database, "capcut-1", { capcutDrafts: [{ draftId: "draft-1" }] });
    assert.throws(
      () => insertProject(database, "capcut-2", { capcutDrafts: [{ draftId: "draft-1" }] }),
      /UNIQUE constraint failed/,
    );
    insertProject(database, "capcut-empty-1", { capcutDrafts: [{ draftId: "" }] });
    insertProject(database, "capcut-empty-2", { capcutDrafts: [{ draftId: "" }] });

    insertProject(database, "audacity-1", { audacityLink: { projectPath: "C:/audio/session.aup3" } });
    assert.throws(
      () => insertProject(database, "audacity-2", { audacityLink: { projectPath: "C:/audio/session.aup3" } }),
      /UNIQUE constraint failed/,
    );
    insertProject(database, "audacity-empty-1", { audacityLink: { projectPath: "" } });
    insertProject(database, "audacity-empty-2", { audacityLink: { projectPath: "" } });

    database.prepare(`
      INSERT INTO research_queries (owner_user_id, kind, query, result_json, captured_at)
      VALUES ('owner-a', 'keyword', 'query', '{}', '2026-10-07')
    `).run();
    assert.equal(database.prepare("SELECT platform FROM research_queries").get().platform, "youtube");
  } finally {
    database.close();
  }
});

test("la migration annule ses index précédents si un doublon CapCut bloque un index ultérieur", () => {
  const database = new DatabaseSync(":memory:");
  try {
    applyBeforeParity(database);
    insertProject(database, "capcut-duplicate-1", { capcutDrafts: [{ draftId: "duplicate-draft" }] });
    insertProject(database, "capcut-duplicate-2", { capcutDrafts: [{ draftId: "duplicate-draft" }] });

    assert.throws(() => applyMigration(database, migrations[5]), /UNIQUE constraint failed/);
    const names = database.prepare("SELECT name FROM sqlite_master WHERE type = 'index'").all().map((index) => index.name);
    assert.ok(uniqueIndexNames.every((name) => !names.includes(name)));
    assert.equal(
      database.prepare("SELECT COUNT(*) AS count FROM sqlite_master WHERE type = 'table' AND name = 'content_media_projection'").get().count,
      0,
    );
    assert.equal(
      database.prepare("PRAGMA table_info(research_queries)").all().some((column) => column.name === "platform"),
      false,
    );
  } finally {
    database.close();
  }
});

test("la migration refuse une table projection legacy hors historique sans segment_details", () => {
  const database = new DatabaseSync(":memory:");
  try {
    applyBeforeParity(database);
    database.exec(`
      CREATE TABLE content_media_projection (
        owner_user_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        media_id TEXT NOT NULL,
        segment_kinds TEXT NOT NULL DEFAULT '',
        PRIMARY KEY(owner_user_id, project_id, media_id)
      )
    `);

    assert.throws(() => applyMigration(database, migrations[5]), /already exists/);
    const names = database.prepare("SELECT name FROM sqlite_master WHERE type = 'index'").all().map((index) => index.name);
    assert.ok(uniqueIndexNames.every((name) => !names.includes(name)));
    assert.equal(
      database.prepare("PRAGMA table_info(research_queries)").all().some((column) => column.name === "platform"),
      false,
    );
    assert.equal(
      database.prepare("PRAGMA table_info(content_media_projection)").all().some((column) => column.name === "segment_details"),
      false,
    );
  } finally {
    database.close();
  }
});
