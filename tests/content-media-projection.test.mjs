import test from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { createProjectRepository } from "../app/server/content-production-project-service.ts";
import { makeBlankProductionProject } from "../backend/domain/content-production.ts";

const now = "2026-09-20T12:00:00.000Z";

/** Shim D1 minimal sur SQLite en mémoire, identique à celui du suite de production. */
function database() {
  const sqlite = new DatabaseSync(":memory:");
  const db = {
    prepare(sql) {
      let values = [];
      return {
        bind(...v) {
          values = v;
          return this;
        },
        async first() {
          return sqlite.prepare(sql).get(...values) ?? null;
        },
        async all() {
          return { results: sqlite.prepare(sql).all(...values) };
        },
        async run() {
          return { meta: { changes: Number(sqlite.prepare(sql).run(...values).changes) } };
        },
        execute() {
          return { meta: { changes: Number(sqlite.prepare(sql).run(...values).changes) } };
        },
      };
    },
    async batch(statements) {
      sqlite.exec("BEGIN");
      try {
        const result = statements.map((s) => s.execute());
        sqlite.exec("COMMIT");
        return result;
      } catch (error) {
        sqlite.exec("ROLLBACK");
        throw error;
      }
    },
  };
  return { db, sqlite };
}

function segment(kind, detail) {
  return { id: `segment-${kind.slice(0, 3)}-${detail}`, kind, detail, note: "", addedAt: now };
}
function treatment(name) {
  return { id: `traitement-${name}`, treatment: name, note: "", addedAt: now };
}
function mediaRecord(overrides) {
  return {
    mediaId: "m",
    sourceRef: "ref",
    label: "label",
    kind: "video",
    surface: "capcut",
    lineage: null,
    classification: "unclassified",
    segments: [],
    treatments: [],
    addedAt: now,
    updatedAt: now,
    ...overrides,
  };
}

function projectWithMedia() {
  const project = makeBlankProductionProject("projection-v4", "Projection v4");
  // Archivé pour éviter l'exigence de liaison CapCut canonique : on teste ici
  // la projection média, pas l'identité de liaison.
  project.archivedAt = now;
  project.media = [
    mediaRecord({
      mediaId: "orig-1",
      sourceRef: "C:\\capcut\\orig1.mp4",
      label: "Original 1",
      classification: "classified",
      segments: [segment("source-ia", "creee-par-toi")],
      treatments: [treatment("montage-improvement")],
    }),
    mediaRecord({
      mediaId: "reused-1",
      sourceRef: "C:\\capcut\\reused1.mp4",
      label: "Reutilise 1",
      classification: "classified",
      segments: [segment("source-existante", "reposte")],
      treatments: [treatment("satisfying-loop"), treatment("immersive-text")],
    }),
    mediaRecord({
      mediaId: "hybrid-1",
      sourceRef: "C:\\capcut\\hybrid1.mp4",
      label: "Hybride 1",
      surface: "workflow",
      classification: "classified",
      segments: [segment("source-ia", "creee-par-toi"), segment("source-existante", "compilation")],
      treatments: [treatment("derivative-generation")],
    }),
    mediaRecord({
      mediaId: "pending-1",
      sourceRef: "C:\\capcut\\pending1.mp4",
      label: "A classer",
      classification: "unclassified",
      segments: [],
      treatments: [],
    }),
  ];
  return project;
}

test("projection D1 : chaque média du JSON est projeté avec son origine calculée", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const project = projectWithMedia();
    const saved = await repo.save("alice", project, { requestId: "proj-save" });

    const rows = await repo.listMedia("alice", { projectId: saved.projectId });
    assert.equal(rows.length, saved.media.length);
    const byId = new Map(rows.map((row) => [row.mediaId, row]));

    assert.equal(byId.get("orig-1").originSummary, "original");
    assert.equal(byId.get("orig-1").classification, "classified");
    assert.equal(byId.get("orig-1").surface, "capcut");
    assert.equal(byId.get("reused-1").originSummary, "reused");
    assert.equal(byId.get("hybrid-1").originSummary, "hybrid");
    assert.equal(byId.get("hybrid-1").surface, "workflow");
    assert.equal(byId.get("pending-1").originSummary, "unclassified");
    assert.equal(byId.get("pending-1").classification, "unclassified");

    // Traitements ordonnés projetés et détail d'origine interrogeable.
    assert.equal(byId.get("reused-1").treatments, "satisfying-loop,immersive-text");
    assert.ok(byId.get("reused-1").segmentDetails.includes("reposte"));
    assert.ok(byId.get("orig-1").segmentKinds.includes("source-ia"));
  } finally {
    sqlite.close();
  }
});

test("projection D1 : la table reste cohérente avec le JSON après réécriture", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    let saved = await repo.save("alice", projectWithMedia(), { requestId: "first" });
    // Retirer un média et reclassifier l'autre : la projection est reconstruite
    // intégralement (DELETE + INSERT), aucune ligne orpheline ne subsiste.
    saved = {
      ...saved,
      media: saved.media
        .filter((media) => media.mediaId !== "pending-1")
        .map((media) => (media.mediaId === "reused-1"
          ? { ...media, segments: [...media.segments, segment("source-ia", "creee-par-toi")] }
          : media)),
    };
    const updated = await repo.save("alice", saved, { requestId: "second" });
    const rows = await repo.listMedia("alice", { projectId: updated.projectId });
    const ids = new Set(rows.map((row) => row.mediaId));
    assert.equal(ids.has("pending-1"), false);
    assert.equal(rows.length, updated.media.length);
    const reused = rows.find((row) => row.mediaId === "reused-1");
    assert.equal(reused.originSummary, "hybrid", "réutilisé + créé pour ce projet => hybrid recalculé dans la projection");
    const count = sqlite.prepare("SELECT count(*) AS n FROM content_media_projection WHERE project_id=?").get(updated.projectId).n;
    assert.equal(count, updated.media.length);
  } finally {
    sqlite.close();
  }
});

test("projection D1 : filtres par origine, classification, détail, traitement et surface", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const saved = await repo.save("alice", projectWithMedia(), { requestId: "filter-save" });
    const scoped = { projectId: saved.projectId };

    const originals = await repo.listMedia("alice", { ...scoped, origin: "original" });
    assert.deepEqual(originals.map((row) => row.mediaId), ["orig-1"]);

    const unclassified = await repo.listMedia("alice", { ...scoped, classification: "unclassified" });
    assert.deepEqual(unclassified.map((row) => row.mediaId), ["pending-1"]);

    const repostes = await repo.listMedia("alice", { ...scoped, detail: "reposte" });
    assert.deepEqual(repostes.map((row) => row.mediaId), ["reused-1"]);

    const looped = await repo.listMedia("alice", { ...scoped, treatment: "satisfying-loop" });
    assert.deepEqual(looped.map((row) => row.mediaId), ["reused-1"]);

    const workflowSurface = await repo.listMedia("alice", { ...scoped, surface: "workflow" });
    assert.deepEqual(workflowSurface.map((row) => row.mediaId), ["hybrid-1"]);
  } finally {
    sqlite.close();
  }
});

test("projection D1 : isolation stricte par propriétaire", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const saved = await repo.save("alice", projectWithMedia(), { requestId: "owner-a" });
    const bobRows = await repo.listMedia("bob", { projectId: saved.projectId });
    assert.deepEqual(bobRows, []);
    const aliceRows = await repo.listMedia("alice", { projectId: saved.projectId });
    assert.equal(aliceRows.length, saved.media.length);
  } finally {
    sqlite.close();
  }
});

test("projection D1 : un média projeté ne peut appartenir qu'au projet porté par son JSON", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const a = await repo.save("alice", { ...projectWithMedia(), projectId: "projet-a" }, { requestId: "a" });
    const b = await repo.save("alice", {
      ...projectWithMedia(),
      projectId: "projet-b",
      media: [mediaRecord({ mediaId: "orig-1", sourceRef: "C:\\autre\\orig1.mp4", classification: "classified", segments: [segment("source-existante", "brut")] })],
    }, { requestId: "b" });
    // mediaId identique ("orig-1") mais projets distincts : pas de collision,
    // la clé primaire est (owner, project, media).
    const aRows = await repo.listMedia("alice", { projectId: a.projectId });
    const bRows = await repo.listMedia("alice", { projectId: b.projectId });
    assert.equal(aRows.find((row) => row.mediaId === "orig-1").originSummary, "original");
    assert.equal(bRows.find((row) => row.mediaId === "orig-1").originSummary, "reused");
    assert.equal(bRows.length, 1);
  } finally {
    sqlite.close();
  }
});

test("conflit de révision : une écriture obsolète est refusée sans écraser la projection", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const saved = await repo.save("alice", projectWithMedia(), { requestId: "rev-1" });
    const stale = { ...saved, revision: saved.revision, media: saved.media.slice(0, 1) };
    // Une première écriture fait avancer la révision.
    await repo.save("alice", { ...saved, title: "Projection v4" }, { requestId: "rev-2" });
    await assert.rejects(
      repo.save("alice", stale, { requestId: "rev-stale", expectedRevision: saved.revision }),
      (error) => error.status === 409,
    );
    const rows = await repo.listMedia("alice", { projectId: saved.projectId });
    assert.equal(rows.length, saved.media.length, "la projection n'a pas été tronquée par l'écriture obsolète");
  } finally {
    sqlite.close();
  }
});

test("liste des projets : filtres origin et classification depuis le résumé calculé", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const project = await repo.save("alice", projectWithMedia(), { requestId: "filters-save" });
    const archived = await repo.save("alice", {
      ...projectWithMedia(),
      projectId: "projet-archive",
      title: "Projection v4",
    }, { requestId: "archived-save" });
    assert.equal(project.classificationSummary.classification, "hybrid");
    assert.equal(archived.classificationSummary.classification, "hybrid");

    // Les deux projets d'essai sont archivés (voir projectWithMedia) : les
    // filtres doivent donc être évalués avec les archives incluses.
    const hybrid = await repo.list("alice", true, { origin: "hybrid" });
    assert.deepEqual(hybrid.map((entry) => entry.projectId).sort(), ["projection-v4", "projet-archive"]);
    const original = await repo.list("alice", true, { origin: "original" });
    assert.deepEqual(original.map((entry) => entry.projectId), []);
    const classified = await repo.list("alice", true, { classification: "classified" });
    assert.equal(classified.length, 2);
    const none = await repo.list("alice", true, { classification: "unclassified" });
    assert.deepEqual(none.map((entry) => entry.projectId), []);
    // Sans archives, aucun projet n'apparaît : les filtres ne contournent pas
    // le filtre d'archivage.
    const visible = await repo.list("alice", false, { origin: "hybrid" });
    assert.deepEqual(visible.map((entry) => entry.projectId), []);
  } finally {
    sqlite.close();
  }
});

test("réinitialisation locale : refus d'agir hors d'une base Miniflare identifiée", () => {
  const scriptPath = path.join(process.cwd(), "tools", "reset-local-db.mjs");
  const tempDir = mkdtempSync(path.join(os.tmpdir(), "tc-reset-guard-"));
  try {
    const result = spawnSync(process.execPath, [scriptPath], { cwd: tempDir, encoding: "utf8", timeout: 20000 });
    assert.notEqual(result.status, 0, "le script doit échouer sans base Miniflare locale identifiable");
    const output = `${result.stderr || ""}${result.stdout || ""}`;
    assert.match(output, /D1 Miniflare|introuvable|Refus|aucune base/i);
  } finally {
    rmSync(tempDir, { recursive: true, force: true });
  }
});
