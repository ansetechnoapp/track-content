import test from "node:test";
import assert from "node:assert/strict";
import {
  makeDefaultProductionProject,
  parseContentProductionProject,
} from "../backend/domain/content-production.ts";
import {
  applyProductionCommand,
  acceptedClip,
  attemptIsCurrent,
  reconcileProduction,
  stageReadiness,
} from "../backend/domain/production-workflow.ts";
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
const now = "2026-08-31T12:00:00.000Z";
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
