import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { inspectCapcutMediaCatalog, inspectVisualVariationData, mergeVisualVariationWatcher, removeVisualVariationRootEntry, selectVisualMedia, setHorizontalMirror } from "../tools/capcut-visual-variation-service.mjs";

function fixture() {
  return {
    canvas_config: { width: 1080, height: 1920 },
    materials: { videos: [
      { id: "reused-material", material_name: "réutilisé.mp4", path: "C:\\media\\reused.mp4", width: 1080, height: 1920, duration: 5000000 },
      { id: "original-material", material_name: "original.mp4", path: "C:\\media\\original.mp4", width: 1080, height: 1920, duration: 5000000 },
    ] },
    tracks: [{ type: "video", id: "track-1", segments: [
      { id: "reused-segment", material_id: "reused-material", target_timerange: { start: 0, duration: 2000000 }, clip: { flip: { horizontal: false } } },
      { id: "original-segment", material_id: "original-material", target_timerange: { start: 2000000, duration: 2000000 }, clip: { flip: { horizontal: false } } },
    ] }],
  };
}

test("the visual inspector groups visible video media and returns stable ids", () => {
  const report = inspectVisualVariationData(fixture());
  assert.equal(report.length, 2);
  assert.equal(report[0].occurrences.length, 1);
  assert.match(report[0].mediaId, /^visual-media-/);
  assert.deepEqual(new Set(selectVisualMedia({ media: report }, "reused").map((media) => media.name)), new Set(["réutilisé.mp4", "original.mp4"]));
});

test("the CapCut catalog includes photos and audio while the mirror report stays video-only", () => {
  const data = fixture();
  data.materials.photos = [{ id: "photo-1", material_name: "photo.png", path: "C:\\media\\photo.png" }];
  data.materials.audios = [{ id: "audio-1", material_name: "voice.wav", path: "C:\\media\\voice.wav" }];
  const catalog = inspectCapcutMediaCatalog(data);
  assert.deepEqual(new Set(catalog.map((media) => media.kind)), new Set(["video", "image", "audio"]));
  assert.equal(catalog.filter((media) => media.kind === "video").length, 2);
});

test("horizontal mirror sets a desired state and is idempotent", () => {
  const data = fixture();
  const report = inspectVisualVariationData(data);
  const reused = report.find((media) => media.name === "réutilisé.mp4");
  assert.ok(reused);
  const first = setHorizontalMirror(data, [reused.mediaId], true);
  assert.equal(first.changedSegmentCount, 1);
  assert.equal(first.data.tracks[0].segments[0].clip.flip.horizontal, true);
  assert.equal(first.data.tracks[0].segments[1].clip.flip.horizontal, false);
  const second = setHorizontalMirror(first.data, [reused.mediaId], true);
  assert.equal(second.changedSegmentCount, 0);
  assert.equal(second.data.tracks[0].segments[0].clip.flip.horizontal, true);
});

test("watcher configuration preserves pending work and runtime evidence", () => {
  const previous = {
    watcherId: "visual-watcher-1",
    projectId: "studio-1",
    draftId: "source-draft",
    title: "Projet",
    contentOrigin: "mixed",
    reusedMediaIds: ["old-media"],
    enabled: true,
    status: "awaiting-link",
    lastSourceFingerprint: "source-fingerprint",
    pendingFingerprint: "pending-fingerprint",
    stableCount: 2,
    pendingLink: { draftId: "copy-draft", name: "Projet", projectPath: "C:/CapCut/copy", operationId: "operation-1" },
    lastResult: { operationId: "operation-1" },
    error: "",
    updatedAt: "2026-09-13T00:00:00.000Z",
  };
  const merged = mergeVisualVariationWatcher(previous, {
    projectId: "studio-1",
    draftId: "copy-draft",
    title: "Projet",
    contentOrigin: "mixed",
    reusedMediaIds: ["new-media"],
    enabled: false,
  });
  assert.equal(merged.draftId, "source-draft");
  assert.equal(merged.status, "awaiting-link");
  assert.equal(merged.pendingLink?.draftId, "copy-draft");
  assert.deepEqual(merged.reusedMediaIds, ["new-media"]);
  assert.equal(merged.enabled, false);
  assert.equal(merged.lastSourceFingerprint, "source-fingerprint");
});

test("failed-copy cleanup removes only the created CapCut registration", () => {
  const rootMetadata = {
    draft_ids: 7,
    all_draft_store: [
      { draft_id: "source", draft_fold_path: "C:/CapCut/source" },
      { draft_id: "copy", draft_fold_path: "C:/CapCut/copy" },
      { draft_id: "other", draft_fold_path: "C:/CapCut/other" },
    ],
  };
  const result = removeVisualVariationRootEntry(rootMetadata, "copy", "C:/CapCut/copy");
  assert.equal(result.removedCount, 1);
  assert.deepEqual(result.metadata.all_draft_store.map((entry) => entry.draft_id), ["source", "other"]);
  assert.equal(result.metadata.draft_ids, 6);
});

test("visual variation recovery closes interrupted jobs once and preserves completed outputs", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-visual-job-recovery-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const previousDataRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  const dataRoot = path.join(root, "Desktop");
  process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
  t.after(() => {
    if (previousDataRoot === undefined) delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    else process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = previousDataRoot;
  });

  const service = await import(`../tools/capcut-visual-variation-service.mjs?recovery=${Date.now()}`);
  const jobsRoot = path.join(dataRoot, "capcut-visual-variation", "jobs");
  const interrupted = [
    {
      jobId: "visual-render-running-before-stop",
      status: "running",
      phase: "Variation 2/3",
      progress: 0.4,
      outputs: [{ mediaId: "media-ready", sourceName: "ready.mp4", fileName: "ready-warm.mp4", sizeBytes: 120, previewUrl: "/ready", downloadUrl: "/ready?download=1" }],
    },
    {
      jobId: "visual-render-queued-before-stop",
      status: "queued",
      phase: "En attente",
      progress: 0,
      outputs: [],
    },
  ].map((job) => ({
    draftId: "draft-a",
    name: "Projet A",
    recipeId: "warm",
    error: "",
    createdAt: "2026-10-03T00:00:00.000Z",
    completedAt: null,
    ...job,
    directory: path.join(jobsRoot, job.jobId),
  }));

  for (const job of interrupted) {
    await mkdir(job.directory, { recursive: true });
    await writeFile(path.join(job.directory, "job.json"), `${JSON.stringify(job, null, 2)}\n`);
  }

  await service.hydrateVisualVariationJobs();
  for (const original of interrupted) {
    const recovered = service.getVisualVariationRender(original.jobId);
    assert.equal(recovered?.status, "failed");
    assert.equal(recovered?.phase, "Interrompu");
    assert.match(recovered?.error || "", /arrêt ou le redémarrage du service local/u);
    assert.ok(recovered?.completedAt);
    assert.equal(recovered?.progress, original.progress);
    assert.deepEqual(JSON.parse(JSON.stringify(recovered?.outputs)), original.outputs, "les sorties déclarées comme terminées restent consultables");
  }

  const beforeRepeat = await Promise.all(interrupted.map((job) => readFile(path.join(job.directory, "job.json"), "utf8")));
  await service.hydrateVisualVariationJobs();
  const afterRepeat = await Promise.all(interrupted.map((job) => readFile(path.join(job.directory, "job.json"), "utf8")));
  assert.deepEqual(afterRepeat, beforeRepeat, "la récupération répétée ne réécrit pas les jobs terminaux");
});
