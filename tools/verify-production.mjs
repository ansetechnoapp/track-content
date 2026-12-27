import fs from "node:fs/promises";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import ffmpeg from "ffmpeg-static";
import { makeDefaultProductionProject } from "../backend/domain/content-production.ts";
import { localServiceUrl } from "./local-service-urls.mjs";
import { newThoughtTree } from "../backend/domain/thought-tree.ts";
const base = process.env.TRACK_APP_URL || `http://127.0.0.1:${process.env.TRACK_APP_PORT || "3100"}`;
await fs.mkdir("work/production-verification", { recursive: true });
const generated = spawnSync(
  ffmpeg,
  [
    "-y",
    "-f",
    "lavfi",
    "-i",
    "color=c=navy:s=180x320:r=10",
    "-t",
    "1",
    "-c:v",
    "libopenh264",
    "-pix_fmt",
    "yuv420p",
    "work/production-verification/clip.mp4",
  ],
  { windowsHide: true, encoding: "utf8" },
);
assert.equal(generated.status, 0, generated.stderr);
const clip = await fs.readFile("work/production-verification/clip.mp4");
let project, restored, tree;
async function json(url, body, method = "POST") {
  const r = await fetch(base + url, {
      method,
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    }),
    b = await r.json();
  assert.ok(r.ok, JSON.stringify({ url, status: r.status, body: b }));
  return b;
}
async function command(command) {
  project = (
    await json(
      "/api/content-production/projects/" + project.projectId + "/commands",
      {
        expectedRevision: project.revision,
        command: { id: crypto.randomUUID(), ...command },
      },
    )
  ).project;
  return project;
}
try {
  tree = newThoughtTree(crypto.randomUUID());
  tree.ideaTitle = "Vérification technique · boucle complète";
  tree.variants[0].angle = "Essai technique synthétique, ne pas publier.";
  tree = (
    await json(
      "/api/ideas/trees",
      { tree, requestId: crypto.randomUUID() },
      "PUT",
    )
  ).tree;
  project = makeDefaultProductionProject();
  project.projectId = crypto.randomUUID();
  project.title = "Vérification technique · ne pas publier";
  project.scenes = project.scenes.slice(0, 1);
  project.assets = project.assets
    .slice(0, 1)
    .map((a) => ({ ...a, status: "validée" }));
  project = (
    await json("/api/content-production/projects", {
      project,
      requestId: crypto.randomUUID(),
    })
  ).project;
  project = (
    await json("/api/ideas/trees/" + tree.ideaId + "/promote", {
      variantId: tree.variants[0].id,
      expectedRevision: tree.revision,
      targetProjectId: project.projectId,
    })
  ).project;
  const again = await json("/api/ideas/trees/" + tree.ideaId + "/promote", {
    variantId: tree.variants[0].id,
    expectedRevision: tree.revision,
  });
  assert.equal(again.project.projectId, project.projectId);
  await command({
    type: "prepare-attempt",
    sceneId: project.scenes[0].id,
    sourceAssetId: project.assets[0].id,
    provider: "Fixture technique locale",
  });
  const attempt = project.workflow.attempts.at(-1),
    mediaId = crypto.randomUUID();
  const up = await fetch(
    base +
      "/api/content-production/projects/" +
      project.projectId +
      "/media?" +
      new URLSearchParams({
        id: mediaId,
        kind: "clip",
        attemptId: attempt.id,
        revision: String(project.revision),
      }),
    { method: "POST", headers: { "X-File-Name": "fixture.mp4" }, body: clip },
  );
  const uploaded = await up.json();
  assert.ok(up.ok, JSON.stringify(uploaded));
  project = uploaded.project;
  assert.equal(project.workflow.media[0].durationMs, 1000);
  const read = await fetch(
    base +
      "/api/content-production/projects/" +
      project.projectId +
      "/media/" +
      mediaId,
  );
  assert.equal(read.status, 200);
  assert.deepEqual(Buffer.from(await read.arrayBuffer()), clip);
  const range = await fetch(
    base +
      "/api/content-production/projects/" +
      project.projectId +
      "/media/" +
      mediaId,
    { headers: { Range: "bytes=0-99" } },
  );
  assert.equal(range.status, 206);
  assert.equal((await range.arrayBuffer()).byteLength, 100);
  await command({
    type: "review-media",
    mediaId,
    decision: "accepted",
    reason: "Contrôle technique de la chaîne : image synthétique de test.",
    checks: { visual: true, motion: true, rights: true, watermark: true },
  });
  await command({
    type: "learning",
    observation: "Le clip réel est conservé et lisible.",
    conclusion: "Le registre est partagé.",
    nextAction: "Archiver le dossier de vérification.",
  });
  const pack = await fetch(
    base + "/api/content-production/projects/" + project.projectId + "/archive",
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        mode: "capcut",
        expectedRevision: project.revision,
      }),
    },
  );
  assert.ok(pack.ok, await pack.clone().text());
  await fs.writeFile(
    "work/production-verification/capcut.zip",
    Buffer.from(await pack.arrayBuffer()),
  );
  project = (
    await (
      await fetch(
        base + "/api/content-production/projects/" + project.projectId,
      )
    ).json()
  ).project;
  const backup = await fetch(
    base + "/api/content-production/projects/" + project.projectId + "/archive",
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        mode: "backup",
        expectedRevision: project.revision,
      }),
    },
  );
  assert.ok(backup.ok, await backup.clone().text());
  const bytes = Buffer.from(await backup.arrayBuffer());
  await fs.writeFile("work/production-verification/sauvegarde.zip", bytes);
  const restore = await fetch(base + "/api/content-production/restore", {
    method: "POST",
    body: bytes,
  });
  const result = await restore.json();
  assert.ok(restore.ok, JSON.stringify(result));
  restored = result.project;
  assert.notEqual(restored.projectId, project.projectId);
  assert.equal(restored.workflow.reviews.length, 1);
  assert.equal(restored.workflow.learnings.length, 1);
  assert.ok(restored.origin && restored.origin.ideaId !== tree.ideaId);
  const restoredFile = await fetch(
    base +
      "/api/content-production/projects/" +
      restored.projectId +
      "/media/" +
      mediaId,
  );
  assert.deepEqual(Buffer.from(await restoredFile.arrayBuffer()), clip);
  const invalid = await fetch(base + "/api/content-production/restore", {
    method: "POST",
    body: "invalid zip",
  });
  assert.equal(invalid.status, 422);
  const csrf = await fetch(
    localServiceUrl("video", `/api/production-media/${project.projectId}/file/${mediaId}`),
    { headers: { Origin: base } },
  );
  assert.equal(csrf.status, 403);
  const miss = await fetch(
    base +
      "/api/content-production/projects/" +
      project.projectId +
      "/media/" +
      crypto.randomUUID(),
  );
  assert.equal(miss.status, 404);
  await fs.writeFile(
    "work/production-verification/result.json",
    JSON.stringify(
      {
        ok: true,
        projectId: project.projectId,
        restoredId: restored.projectId,
        ideaId: tree.ideaId,
        restoredIdeaId: restored.origin.ideaId,
        checks: [
          "promotion idempotente",
          "clip importé",
          "empreinte identique",
          "lecture Range",
          "validation humaine",
          "apprentissage",
          "pack ZIP",
          "sauvegarde ZIP",
          "restauration sans écrasement",
          "médias restaurés",
          "ZIP invalide refusé",
          "accès direct navigateur refusé",
          "média absent 404",
        ],
      },
      null,
      2,
    ),
  );
  console.log(
    "PASS: parcours API complet, lecture média, pack et restauration. IDs enregistrés dans le rapport de vérification.",
  );
} finally {
  for (const p of [project, restored].filter(Boolean)) {
    const r = await fetch(
      base + "/api/content-production/projects/" + p.projectId,
    );
    if (r.ok) {
      const current = (await r.json()).project;
      await json(
        "/api/content-production/projects/" + p.projectId,
        {
          project: { ...current, archivedAt: new Date().toISOString() },
          requestId: crypto.randomUUID(),
        },
        "PUT",
      );
    }
  }
  for (const id of [tree?.ideaId, restored?.origin?.ideaId].filter(Boolean)) {
    const trees = (await (await fetch(base + "/api/ideas/trees")).json()).trees;
    const t = trees.find((t) => t.ideaId === id);
    if (t)
      await json(
        "/api/ideas/trees",
        {
          tree: { ...t, status: "Archivée · vérification technique" },
          requestId: crypto.randomUUID(),
        },
        "PUT",
      );
  }
}
