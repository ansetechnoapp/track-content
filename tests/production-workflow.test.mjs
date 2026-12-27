import test from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import {
  makeDefaultProductionProject,
  makeBlankProductionProject,
  parseContentProductionProject,
} from "../backend/domain/content-production.ts";
import { COMPARISON_TIMELINE_PROFILE } from "../backend/domain/video-comparison.ts";
import { initialThoughtTree } from "../backend/domain/thought-tree.ts";
import {
  applyProductionCommand,
  acceptedClip,
  attemptIsCurrent,
  reconcileProduction,
  stageReadiness,
} from "../backend/domain/production-workflow.ts";
import { mergeDocuments } from "../app/features/production/merge-documents.ts";
import { createProjectRepository } from "../app/server/content-production-project-service.ts";
import { readContentProductionProjectBody } from "../app/server/content-production-project-request.ts";
import { createThoughtRepository } from "../app/server/thought-tree-service.ts";
import { readZip, writeZip } from "../tools/production-archive.mjs";

test("le montage final est lié aux clips et consignes réellement contrôlés", () => {
  let p = accepted();
  p.scenes = p.scenes.slice(0, 1);
  p.assets = p.assets.slice(0, 1);
  p = command(
    p,
    {
      id: "final-import",
      type: "attach-media",
      media: {
        id: "final-file",
        kind: "final",
        attemptId: null,
        fileName: "final.mp4",
        mimeType: "video/mp4",
        size: 100,
        width: 576,
        height: 1024,
        durationMs: 5000,
        sha256: "b".repeat(64),
        createdAt: now,
      },
    },
    { allowMedia: true },
  );
  assert.equal(stageReadiness(p).capcut, true);
  assert.equal(
    stageReadiness({ ...p, voiceNote: "Nouvelle narration" }).capcut,
    false,
  );
  const rejected = structuredClone(p);
  rejected.assets[0].status = "rejetée";
  assert.equal(acceptedClip(rejected, rejected.scenes[0].id), undefined);
  assert.equal(stageReadiness(rejected).capcut, false);
  assert.equal(rejected.workflow.media.length, 2);
});

test("un identifiant de commande ne peut pas être rejoué avec un autre contenu", () => {
  const p = makeDefaultProductionProject(),
    c = { id: "same-command", type: "learning", observation: "A" };
  const first = command(p, c);
  assert.equal(command(first, c).workflow.events.length, 1);
  assert.throws(
    () => command(first, { ...c, observation: "B" }),
    (e) => e.status === 409,
  );
});

test("les sauvegardes précédentes restent bornées et récupérables", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    let p = await repo.save("alice", archivedDefaultProject(), {
      requestId: "history-start",
    });
    for (let i = 0; i < 23; i++)
      p = await repo.save(
        "alice",
        { ...p, title: `Révision ${i}` },
        { requestId: `history-${i}` },
      );
    assert.equal(
      sqlite
        .prepare("SELECT count(*) AS n FROM production_document_history")
        .get().n,
      20,
    );
    const latest = sqlite
      .prepare(
        "SELECT document_json FROM production_document_history ORDER BY revision DESC LIMIT 1",
      )
      .get();
    assert.equal(JSON.parse(latest.document_json).title, "Révision 21");
  } finally {
    sqlite.close();
  }
});

test("la limite du document se mesure en octets avant d’écrire dans D1", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db),
      p = archivedDefaultProject();
    p.script = "é".repeat(800000);
    await assert.rejects(
      repo.save("alice", p, { requestId: "oversize" }),
      (e) => e.status === 413,
    );
    assert.equal(await repo.get("alice", p.projectId), null);
  } finally {
    sqlite.close();
  }
});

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
          return {
            meta: {
              changes: Number(sqlite.prepare(sql).run(...values).changes),
            },
          };
        },
        execute() {
          return {
            meta: {
              changes: Number(sqlite.prepare(sql).run(...values).changes),
            },
          };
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
const now = "2026-08-31T12:00:00.000Z";
function archivedDefaultProject() {
  const project = makeDefaultProductionProject();
  project.archivedAt = now;
  return project;
}
function command(p, c, options = {}) {
  return applyProductionCommand(p, c, "tester", now, options);
}
function prepared() {
  const p = makeDefaultProductionProject();
  p.assets[0].status = "validée";
  return command(p, {
    id: "attempt-1",
    type: "prepare-attempt",
    sceneId: p.scenes[0].id,
    sourceAssetId: p.assets[0].id,
    provider: "manual",
  });
}
function imported() {
  const p = prepared();
  return command(
    p,
    {
      id: "upload-1",
      type: "attach-media",
      media: {
        id: "media-1",
        attemptId: "attempt-1",
        kind: "clip",
        fileName: "test.mp4",
        mimeType: "video/mp4",
        size: 100,
        width: 576,
        height: 1024,
        durationMs: 5000,
        sha256: "a".repeat(64),
        createdAt: now,
      },
    },
    { allowMedia: true },
  );
}
function accepted() {
  return command(imported(), {
    id: "review-1",
    type: "review-media",
    mediaId: "media-1",
    decision: "accepted",
    reason: "Contrôles humains terminés",
    checks: { visual: true, motion: true, rights: true, watermark: true },
  });
}

test("un téléchargement ne vaut pas une validation, et les quatre contrôles sont obligatoires", () => {
  const p = imported();
  assert.equal(acceptedClip(p, p.scenes[0].id), undefined);
  assert.throws(() =>
    command(p, {
      id: "r",
      type: "review-media",
      mediaId: "media-1",
      decision: "accepted",
      reason: "ok",
      checks: { visual: true },
    }),
  );
  assert.equal(acceptedClip(accepted(), p.scenes[0].id)?.id, "media-1");
  assert.throws(() =>
    command(prepared(), {
      id: "r",
      type: "review-media",
      mediaId: "media-1",
      decision: "accepted",
      reason: "aucun fichier",
    }),
  );
});
test("réviser le prompt conserve les preuves historiques et invalide leur acceptation actuelle", () => {
  const p = accepted(),
    q = structuredClone(p);
  q.assets[0].prompt += " Modifier la caméra.";
  const next = reconcileProduction(q, p);
  assert.equal(next.workflow.media.length, 1);
  assert.equal(next.workflow.reviews.length, 1);
  assert.equal(attemptIsCurrent(next, next.workflow.attempts[0]), false);
  assert.equal(acceptedClip(next, next.scenes[0].id), undefined);
});
test("les notes seules ne valident ni animation, ni montage, ni publication", () => {
  const p = makeDefaultProductionProject();
  p.animationNote = "fait";
  p.capcutNote = "fait";
  p.publicationNote = "fait";
  const r = stageReadiness(p);
  assert.equal(r.animation, false);
  assert.equal(r.capcut, false);
  assert.equal(r.publication, false);
});
test("les actions ne peuvent pas importer des métadonnées sans le service de fichiers", () => {
  assert.throws(() =>
    command(prepared(), { id: "fraud", type: "attach-media", media: {} }),
  );
  assert.throws(() =>
    command(prepared(), { id: "pack", type: "record-package", package: {} }),
  );
});
test("le parseur préserve les prompts, sources et versions personnelles", () => {
  const p = makeDefaultProductionProject();
  p.assets[0].prompt = "Mon prompt à compléter";
  p.assets[0].fileName = "personnel.webp";
  p.assets[0].version = "personnelle";
  p.assets[0].src = "/production/personnel.webp";
  p.assets.pop();
  const q = parseContentProductionProject(p);
  assert.equal(q.assets.length, p.assets.length);
  assert.deepEqual(q.assets[0], p.assets[0]);
  assert.equal(q.revision, 0);
});
test("fusion à trois versions : changements indépendants, conflit explicite et suppression", () => {
  const b = { title: "A", note: "B", revision: 1, items: [{ id: "x", v: 1 }] };
  let m = mergeDocuments(
    b,
    { ...b, title: "local" },
    { ...b, note: "remote", revision: 2 },
  );
  assert.equal(m.conflicts.length, 0);
  assert.equal(m.merged.title, "local");
  assert.equal(m.merged.note, "remote");
  assert.equal(m.merged.revision, 2);
  m = mergeDocuments(
    b,
    { ...b, title: "local" },
    { ...b, title: "remote", revision: 2 },
  );
  assert.equal(m.conflicts[0].path, "title");
  m = mergeDocuments(b, { ...b, items: [] }, { ...b, note: "remote" });
  assert.deepEqual(m.merged.items, []);
});
test("D1 : révision, isolation par compte, conflits et requêtes rejouées", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db),
      p = archivedDefaultProject();
    const a = await repo.save("alice", p, { requestId: "first" });
    assert.equal(a.revision, 1);
    const replay = await repo.save("alice", p, { requestId: "first" });
    assert.equal(replay.revision, 1);
    assert.equal(await repo.get("bob", p.projectId), null);
    assert.deepEqual(await repo.list("bob"), []);
    await assert.rejects(
      repo.save("alice", { ...p, title: "modifié" }, { requestId: "first" }),
      (e) => e.status === 409,
    );
    await assert.rejects(
      repo.save("alice", p, { requestId: "stale" }),
      (e) => e.status === 409 && e.current.revision === 1,
    );
    const results = await Promise.allSettled([
      repo.save("alice", { ...a, title: "a" }, { requestId: "a" }),
      repo.save("alice", { ...a, title: "b" }, { requestId: "b" }),
    ]);
    assert.equal(results.filter((r) => r.status === "fulfilled").length, 1);
    assert.equal((await repo.get("alice", p.projectId)).revision, 2);
    assert.equal(
      sqlite
        .prepare("SELECT count(*) AS n FROM production_document_history")
        .get().n,
      1,
    );
  } finally {
    sqlite.close();
  }
});
test("D1 : les liaisons Studio/CapCut restent uniques et portent le titre exact", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db);
    const studioA = makeBlankProductionProject("studio-a", "Studio A");
    studioA.capcutDrafts = [{
      draftId: "capcut-1",
      label: "Studio A",
      linkedAt: now,
      relation: "linked",
    }];
    await repo.save("alice", studioA, { requestId: "capcut-link-a" });

    const studioB = makeBlankProductionProject("studio-b", "Studio B");
    await assert.rejects(
      repo.save("alice", {
        ...studioB,
        capcutDrafts: [{ draftId: "capcut-1", label: "Studio B", linkedAt: now, relation: "linked" }],
      }, { requestId: "capcut-link-conflict" }),
      (e) => e.status === 409 && /déjà lié/.test(e.message),
    );
    await assert.rejects(
      repo.save("alice", {
        ...studioB,
        capcutDrafts: [
          { draftId: "capcut-2", label: "Studio B", linkedAt: now, relation: "linked" },
          { draftId: "capcut-3", label: "Studio B", linkedAt: now, relation: "linked" },
        ],
      }, { requestId: "capcut-link-many" }),
      (e) => e.status === 409 && /un seul projet CapCut/.test(e.message),
    );
    await assert.rejects(
      repo.save("alice", {
        ...studioB,
        capcutDrafts: [{ draftId: "capcut-4", label: "Titre différent", linkedAt: now, relation: "linked" }],
      }, { requestId: "capcut-link-title" }),
      (e) => e.status === 409 && /exactement identique/.test(e.message),
    );
    const renameAttempt = {
      ...studioA,
      title: "Studio A renommé",
      revision: (await repo.get("alice", "studio-a")).revision,
      capcutDrafts: [{ draftId: "capcut-1", label: "Studio A renommé", linkedAt: now, relation: "linked" }],
    };
    await assert.rejects(
      repo.save("alice", renameAttempt, { requestId: "capcut-link-rename" }),
      (e) => e.status === 409 && /titre Studio ne peut pas changer/.test(e.message),
    );
    assert.deepEqual((await repo.get("alice", "studio-a")).capcutDrafts.map((link) => link.draftId), ["capcut-1"]);
    assert.equal(sqlite.prepare("SELECT count(*) AS n FROM content_production_projects").get().n, 1);
  } finally {
    sqlite.close();
  }
});
test("les requêtes API refusent les liaisons invalides avant normalisation", () => {
  const project = makeBlankProductionProject("request-guard", "Projet requête");
  assert.throws(
    () => readContentProductionProjectBody({
      project: {
        ...project,
        capcutDrafts: [
          { draftId: "request-a", label: project.title, linkedAt: now, relation: "linked" },
          { draftId: "request-b", label: project.title, linkedAt: now, relation: "linked" },
        ],
      },
    }),
    (e) => e.status === 409 && /un seul projet CapCut/.test(e.message),
  );
  assert.throws(
    () => readContentProductionProjectBody({
      project: {
        ...project,
        capcutDrafts: [{ draftId: "request-c", label: "Autre titre", linkedAt: now, relation: "linked" }],
      },
    }),
    (e) => e.status === 409 && /exactement identique/.test(e.message),
  );
});
test("D1 : get, list et listMedia ne réparent pas les identités persistées", async () => {
  const { db, sqlite } = database();
  try {
    sqlite.exec("CREATE TABLE content_production_projects (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,title TEXT NOT NULL,project_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'idee',niche TEXT NOT NULL DEFAULT '',content_type TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id))");
    const first = makeBlankProductionProject("read-duplicate-a", "Lecture doublon A");
    const second = makeBlankProductionProject("read-duplicate-b", "Lecture doublon B");
    for (const project of [first, second])
      project.capcutDrafts = [{ draftId: "duplicate-draft", label: project.title, linkedAt: now, relation: "linked" }];
    const noLink = makeBlankProductionProject("read-no-link", "Lecture sans liaison");
    const mixed = makeBlankProductionProject("read-ambiguous", "Lecture ambiguë");
    mixed.capcutDrafts = [{ draftId: "mixed-draft", label: "Ancien titre CapCut", linkedAt: now, relation: "linked" }];
    mixed.comparison = {
      ...mixed.comparison,
      capcutDraftId: "mixed-draft",
      capcutProjectPath: "C:\\CapCut\\mixed-draft",
      capcutCreatedAt: now,
      capcutTimelineProfile: COMPARISON_TIMELINE_PROFILE,
      planStatus: "monté dans CapCut",
    };
    const originals = new Map();
    for (const project of [first, second, noLink, mixed]) {
      const json = JSON.stringify(project);
      originals.set(project.projectId, json);
      sqlite.prepare("INSERT INTO content_production_projects (owner_user_id,project_id,title,project_json,status,niche,content_type,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?)").run("alice", project.projectId, project.title, JSON.stringify(project), "idee", project.niche, project.contentType, project.updatedAt, project.updatedAt);
    }
    const repo = createProjectRepository(db);
    assert.equal((await repo.get("alice", first.projectId)).capcutDrafts[0].draftId, "duplicate-draft");
    assert.equal((await repo.list("alice", true)).length, 4);
    assert.deepEqual(await repo.listMedia("alice"), []);
    assert.equal(sqlite.prepare("SELECT count(*) AS n FROM sqlite_master WHERE type='index' AND name IN ('idx_production_origin','idx_content_production_capcut_draft_owner','idx_content_production_audacity_path_owner')").get().n, 0);

    await assert.rejects(
      repo.save("alice", makeBlankProductionProject("read-save-blocked", "Sauvegarde bloquée"), { requestId: "legacy-duplicates" }),
      (error) => error.status === 409 && /doublons/.test(error.message),
    );
    assert.equal(sqlite.prepare("SELECT count(*) AS n FROM sqlite_master WHERE type='index' AND name IN ('idx_production_origin','idx_content_production_capcut_draft_owner','idx_content_production_audacity_path_owner')").get().n, 0, "le batch d’index doit être transactionnel");

    const stored = sqlite.prepare("SELECT project_id,project_json FROM content_production_projects WHERE owner_user_id='alice'").all();
    for (const row of stored)
      assert.equal(row.project_json, originals.get(row.project_id), `${row.project_id} doit rester inchangé`);
    assert.equal(sqlite.prepare("SELECT count(*) AS n FROM content_production_projects WHERE json_extract(project_json,'$.capcutDrafts[0].draftId')='duplicate-draft'").get().n, 2);
    assert.equal(JSON.parse(stored.find((row) => row.project_id === noLink.projectId).project_json).archivedAt, noLink.archivedAt);
    assert.equal(JSON.parse(stored.find((row) => row.project_id === mixed.projectId).project_json).comparison.capcutDraftId, "mixed-draft");
  } finally {
    sqlite.close();
  }
});
test("D1 : un état sauvegardé pendant une lecture n’est pas écrasé par un snapshot ancien", async () => {
  const { db, sqlite } = database();
  try {
    sqlite.exec("CREATE TABLE content_production_projects (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,title TEXT NOT NULL,project_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'idee',niche TEXT NOT NULL DEFAULT '',content_type TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id))");
    const stale = makeBlankProductionProject("read-race", "Projet concurrent");
    stale.capcutDrafts = [{ draftId: "race-draft", label: "Ancien titre", linkedAt: now, relation: "linked" }];
    stale.comparison = {
      ...stale.comparison,
      capcutDraftId: "race-draft",
      capcutProjectPath: "C:\\CapCut\\race-draft",
      capcutCreatedAt: now,
      capcutTimelineProfile: COMPARISON_TIMELINE_PROFILE,
      planStatus: "monté dans CapCut",
    };
    const newer = structuredClone(stale);
    newer.capcutDrafts[0].label = newer.title;
    newer.script = "Sauvegarde concurrente récente";
    newer.revision = 8;
    newer.updatedAt = "2026-09-22T12:00:00.000Z";
    sqlite.prepare("INSERT INTO content_production_projects (owner_user_id,project_id,title,project_json,status,niche,content_type,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?)").run("alice", stale.projectId, stale.title, JSON.stringify(stale), "idee", stale.niche, stale.contentType, stale.updatedAt, stale.updatedAt);

    let concurrentWriteApplied = false;
    const prepare = db.prepare.bind(db);
    db.prepare = (sql) => {
      const statement = prepare(sql);
      if (!sql.includes("FROM content_production_projects")) return statement;
      return {
        bind(...values) {
          statement.bind(...values);
          return this;
        },
        async all() {
          const result = await statement.all();
          if (!concurrentWriteApplied) {
            sqlite.prepare("UPDATE content_production_projects SET project_json=?,updated_at=? WHERE owner_user_id=? AND project_id=?").run(JSON.stringify(newer), newer.updatedAt, "alice", newer.projectId);
            concurrentWriteApplied = true;
          }
          return result;
        },
      };
    };

    await createProjectRepository(db).list("alice", true);
    assert.equal(concurrentWriteApplied, true);
    const stored = sqlite.prepare("SELECT project_json,updated_at FROM content_production_projects WHERE owner_user_id='alice' AND project_id=?").get(newer.projectId);
    assert.equal(stored.project_json, JSON.stringify(newer));
    assert.equal(stored.updated_at, newer.updatedAt);
  } finally {
    sqlite.close();
  }
});
test("D1 : un échec ALTER est propagé si la colonne segment_details manque", async () => {
  const { db, sqlite } = database();
  try {
    sqlite.exec("CREATE TABLE content_media_projection (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,media_id TEXT NOT NULL,source_ref TEXT NOT NULL DEFAULT '',label TEXT NOT NULL DEFAULT '',kind TEXT NOT NULL DEFAULT 'other',surface TEXT NOT NULL DEFAULT 'workflow',classification TEXT NOT NULL DEFAULT 'unclassified',origin_summary TEXT NOT NULL DEFAULT 'unclassified',segment_kinds TEXT NOT NULL DEFAULT '',treatments TEXT NOT NULL DEFAULT '',parent_media_id TEXT NOT NULL DEFAULT '',added_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id,media_id))");
    const alterError = new Error("simulated ALTER permission failure");
    const prepare = db.prepare.bind(db);
    db.prepare = (sql) => sql === "ALTER TABLE content_media_projection ADD COLUMN segment_details TEXT NOT NULL DEFAULT ''"
      ? { run: async () => { throw alterError; } }
      : prepare(sql);

    await assert.rejects(
      createProjectRepository(db).list("alice"),
      (error) => error === alterError,
    );
    assert.equal(sqlite.prepare("PRAGMA table_info(content_media_projection)").all().some((column) => column.name === "segment_details"), false);
  } finally {
    sqlite.close();
  }
});
test("D1 : un JSON persistant corrompu devient une erreur interne sans écriture", async () => {
  const { db, sqlite } = database();
  try {
    sqlite.exec("CREATE TABLE content_production_projects (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,title TEXT NOT NULL,project_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'idee',niche TEXT NOT NULL DEFAULT '',content_type TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id))");
    sqlite.prepare("INSERT INTO content_production_projects (owner_user_id,project_id,title,project_json,status,niche,content_type,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?)").run("alice", "corrupt-project", "Corrompu", "{not-json", "idee", "", "", now, now);
    const repo = createProjectRepository(db);
    await assert.rejects(
      repo.get("alice", "corrupt-project"),
      (error) => error.name === "ProductionError" && error.status === 500 && error.cause instanceof SyntaxError,
    );
    assert.equal(sqlite.prepare("SELECT project_json FROM content_production_projects WHERE project_id='corrupt-project'").get().project_json, "{not-json");
    await assert.rejects(
      repo.save("alice", makeBlankProductionProject("blocked-save", "Sauvegarde suspendue"), { requestId: "corrupt-store" }),
      (error) => error.status === 409 && /JSON invalide/.test(error.message),
    );
    assert.equal(sqlite.prepare("SELECT project_json FROM content_production_projects WHERE project_id='corrupt-project'").get().project_json, "{not-json");
    assert.equal(sqlite.prepare("SELECT count(*) AS n FROM sqlite_master WHERE type='index' AND name IN ('idx_production_origin','idx_content_production_capcut_draft_owner','idx_content_production_audacity_path_owner')").get().n, 0);
  } finally {
    sqlite.close();
  }
});
test("D1 : une écriture de page ne peut pas inventer ni écraser le registre des preuves", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createProjectRepository(db),
      p = accepted();
    p.capcutDrafts = [{
      draftId: `capcut-${p.projectId}`,
      label: p.title,
      linkedAt: now,
      relation: "linked",
    }];
    await assert.rejects(repo.save("alice", p, { requestId: "bad" }));
    const saved = await repo.save("alice", p, {
      requestId: "trusted",
      trustedWorkflow: true,
    });
    const edit = {
      ...saved,
      script: "nouveau script",
      workflow: makeDefaultProductionProject().workflow,
    };
    const next = await repo.save("alice", edit, { requestId: "editor" });
    assert.equal(next.workflow.media.length, 1);
    assert.equal(next.workflow.reviews.length, 1);
  } finally {
    sqlite.close();
  }
});
test("D1 : les arbres utilisent content_ideas avec le même contrôle de concurrence", async () => {
  const { db, sqlite } = database();
  try {
    const repo = createThoughtRepository(db),
      a = await repo.save("alice", initialThoughtTree, "tree-create");
    assert.equal(a.revision, 1);
    assert.equal((await repo.list("alice")).length, 1);
    assert.equal((await repo.list("bob")).length, 0);
    await assert.rejects(
      repo.save("alice", initialThoughtTree, "tree-stale"),
      (e) => e.status === 409,
    );
    const row = sqlite.prepare("SELECT idea_json FROM content_ideas").get();
    assert.equal(
      JSON.parse(row.idea_json).tree.ideaId,
      initialThoughtTree.ideaId,
    );
  } finally {
    sqlite.close();
  }
});
test("ZIP : contenu binaire récupérable, corruption et chemins dangereux refusés", () => {
  const zip = writeZip([
      ["manifest.json", Buffer.from('{"ok":true}')],
      ["media/clip.mp4", Buffer.from([0, 1, 2, 255])],
    ]),
    files = readZip(zip);
  assert.deepEqual([...files.get("media/clip.mp4")], [0, 1, 2, 255]);
  const bad = Buffer.from(zip);
  bad[50] ^= 1;
  assert.throws(() => readZip(bad));
  assert.throws(() => writeZip([["../secret", Buffer.from("x")]]));
  assert.throws(() => readZip(Buffer.from("invalid")));
});
