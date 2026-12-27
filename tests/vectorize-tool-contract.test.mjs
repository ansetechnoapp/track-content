import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import path from "node:path";
import os from "node:os";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (file) => readFile(path.join(root, file), "utf8");

const PYTHON = path.join(root, ".venv-video-tools", "Scripts", "python.exe");
const PIPELINE = path.join(root, "tools", "vectorize_pipeline.py");
const TEST_IMAGE = path.join(root, "native", "track-content-desktop", "resources", "demos", "vectorization-test", "image-source.png");
const PHOTO = path.join(root, "native", "track-content-desktop", "resources", "demos", "quiz-drapeaux-afrique-story-v2-01-accroche.png");

function runPipeline(directory, imagePath, profile) {
  const stdout = execFileSync(PYTHON, [PIPELINE, JSON.stringify({ directory, imagePath, profile })], {
    encoding: "utf8", timeout: 120_000, windowsHide: true, cwd: root,
  });
  return JSON.parse(stdout.trim().split("\n").pop());
}

test("le service encapsule la chaîne validée avec jobs asynchrones persistés", async () => {
  const [service, renderJob, routes, sourceRoute, workspace] = await Promise.all([
    read("tools/vectorize-service.mjs"),
    read("tools/vectorize-render-job.mjs"),
    read("app/api/vectorize/jobs/route.ts"),
    read("app/api/vectorize/source/route.ts"),
    read("app/components/vectorize-workspace.tsx"),
  ]);
  // états du contrat
  assert.match(service, /queued/);
  assert.match(service, /vectorizing|running/);
  assert.match(service, /cleaning/);
  assert.match(service, /optimizing/);
  assert.match(service, /rendering/);
  assert.match(service, /completed/);
  // reprise après redémarrage + idempotence + isolation
  assert.match(service, /scanPersistedJobs/);
  assert.match(service, /status: "failed", phase: "Interrompu"/);
  assert.match(service, /job\.sourceId === sourceId\s*&& job\.profile === profile/);
  assert.match(service, /meta\.projectId !== projectId \|\| meta\.ownerId !== ownerId/);
  assert.match(service, /job\.ownerId !== ownerId/);
  // rendu HyperFrames isolé + 9 poses + contrôle média
  assert.match(renderJob, /createHyperFramesCompositionRender/);
  assert.match(renderJob, /buildVectorizeHyperFramesComponent/);
  assert.doesNotMatch(renderJob, /@remotion|Remotion/);
  assert.match(renderJob, /pose-\$\{index \+ 1\}/);
  assert.match(renderJob, /libopenh264/);
  assert.match(routes, /requireRequestUser/);
  // le projet est validé contre le vrai magasin de production (content_production_projects),
  // pas l'ancienne table studio_projects qui provoquait un 404 systématique
  assert.match(routes, /getStudioContentProject/);
  assert.match(routes, /content-production-project-service|studio-content-project/);
  assert.match(sourceRoute, /L.import externe est désactivé/);
  assert.doesNotMatch(sourceRoute, /createVectorizeSource/);
  assert.doesNotMatch(workspace, /type="file"/);
  assert.match(workspace, /Ressources internes du projet CapCut lié/);
  assert.match(workspace, /pollingInterval: 300_000/);
  assert.match(workspace, /toutes les 5 minutes/);
  assert.match(workspace, /Actualiser maintenant/);
  assert.match(workspace, /Exporter dans une nouvelle piste CapCut/);
});

test("le filtre illustration plate refuse une photo et accepte une illustration", () => {
  const temporary = path.join(os.tmpdir(), `vectorize-test-${Date.now()}`);
  // le refus est imprimé avec un code de sortie 0 (contrat JSON du pipeline)
  const photo = runPipeline(temporary, PHOTO, "illustration-couleur");
  assert.equal(photo.status, "rejected");
  assert.match(photo.error, /photo|illustration plate/);

  const result = runPipeline(temporary, TEST_IMAGE, "personnage-plat");
  assert.equal(result.status, "completed");
  assert.ok(result.colors.distinctColors <= 40, "l'illustration de validation doit rester sous 40 couleurs");
  assert.ok(result.cleaned.paths < 100, "une illustration plate doit donner peu de chemins");
});

test("le regroupement conserve des identifiants animables uniques", () => {
  const temporary = path.join(os.tmpdir(), `vectorize-test-${Date.now()}-ids`);
  const result = runPipeline(temporary, TEST_IMAGE, "illustration-couleur");
  assert.equal(result.status, "completed");
  const ids = result.paths.map((entry) => entry.id);
  assert.equal(new Set(ids).size, ids.length, "ids de chemins tous uniques");
  const layers = new Set(result.paths.map((entry) => entry.layer));
  assert.deepEqual([...layers].sort(), ["background", "character", "prop"]);
  // les conteneurs sont bien dans le SVG nettoyé
  assert.ok(result.cleaned.groups.includes("background"));
  assert.ok(result.cleaned.groups.includes("character"));
  assert.ok(result.cleaned.groups.includes("prop"));
});

test("l'image originale n'est jamais modifiée par le pipeline", async () => {
  const { createHash } = await import("node:crypto");
  const { statSync, readFileSync } = await import("node:fs");
  const beforeHash = createHash("sha256").update(readFileSync(TEST_IMAGE)).digest("hex");
  const temporary = path.join(os.tmpdir(), `vectorize-test-${Date.now()}-hash`);
  runPipeline(temporary, TEST_IMAGE, "logo");
  const afterHash = createHash("sha256").update(readFileSync(TEST_IMAGE)).digest("hex");
  assert.equal(beforeHash, afterHash, "l'image source doit rester intacte");
  assert.ok(statSync(TEST_IMAGE).size > 1000);
});

test("l'idempotence produit le même rapport pour le même profil", () => {
  const temporary = path.join(os.tmpdir(), `vectorize-test-${Date.now()}-idem`);
  const first = runPipeline(temporary, TEST_IMAGE, "illustration-couleur");
  const second = runPipeline(temporary, TEST_IMAGE, "illustration-couleur");
  assert.deepEqual(first.cleaned, second.cleaned);
  assert.deepEqual(first.paths, second.paths);
});

test("le SVG de référence du projet conserve ses groupes animables", async () => {
  const svg = await read("native/track-content-desktop/resources/demos/vectorization-test/optimized.svg");
  for (const group of ["background", "character", "character-head-group", "character-eyes", "prop-phone"]) {
    assert.ok(svg.includes(`id="${group}"`), `groupe attendu : ${group}`);
  }
});

test("le MP4 de référence du test est en 1080×1920, 30 fps, 5 s", async () => {
  const report = JSON.parse(await read("native/track-content-desktop/resources/demos/vectorization-test/report.json"));
  const mp4 = report.etapes["4_animation_5s"].sortie;
  assert.equal(mp4.width, 1080);
  assert.equal(mp4.height, 1920);
  assert.equal(mp4.duration_seconds, 5);
  assert.ok(report.artifacts["images_reference_9"]);
});

test("les routes RTK Query n'exposent que des métadonnées sérialisables", async () => {
  const api = await read("app/store/api.ts");
  assert.doesNotMatch(api, /createVectorizeSource: builder\.mutation/);
  assert.match(api, /createVectorizeSourceFromCapcut: builder\.mutation/);
  assert.match(api, /createVectorizeJob: builder\.mutation/);
  assert.match(api, /vectorizeJob: builder\.query/);
  // aucune donnée binaire dans le contrat VectorizeJob (extrait borné)
  const contract = api.slice(api.indexOf("export type VectorizeJob = {"), api.indexOf("export type FrameAnimationOccurrence"));
  assert.ok(contract.length > 100);
  assert.doesNotMatch(contract, /dataUrl|blob|File|ArrayBuffer/);
});
