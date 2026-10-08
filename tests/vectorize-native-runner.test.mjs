import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { copyVerifiedOutputs, parseArgs, resolveDesktopPython, sourceImageFormatMatchesPath, verifyDesktopLinkAt } from "../tools/vectorize-native-runner.mjs";
import { getAgentScript } from "../tools/agent-script-registry.mjs";

async function withDesktopDatabase(callback) {
  const dataDir = await mkdtemp(path.join(tmpdir(), "track-content-vectorize-desktop-"));
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
  database.exec(`
    CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL, current_revision INTEGER NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links (project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL UNIQUE, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
    INSERT INTO projects VALUES ('project-a', 'Projet A', 4, NULL);
    INSERT INTO capcut_links VALUES ('project-a', 'draft-a', 'Projet A', 'Projet A');
  `);
  database.close();
  try { await callback(dataDir); }
  finally { await rm(dataDir, { recursive: true, force: true }); }
}

const contextArgs = ["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A", "--expected-revision", "4"];

test("Vectorize Desktop resolves Python from the packaged runtime instead of the repository venv", () => {
  assert.equal(
    resolveDesktopPython("C:\\Program Files\\Track Content\\runtime"),
    path.resolve("C:\\Program Files\\Track Content\\runtime\\python\\python.exe"),
  );
  assert.doesNotMatch(resolveDesktopPython("C:\\Program Files\\Track Content\\runtime"), /\.venv-video-tools/i);
});

test("Vectorize runner accepts only closed actions and validated context", () => {
  const result = parseArgs(["--action", "preflight", ...contextArgs, "--source-media-id", "photo-1", "--profile", "logo"]);
  assert.deepEqual(result, {
    action: "preflight", projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", expectedRevision: 4,
    sourceMediaId: "photo-1", profile: "logo", prompt: "", jobId: "",
  });
  assert.throws(() => parseArgs(["--action", "run", ...contextArgs]), /image du brouillon/);
  assert.throws(() => parseArgs(["--action", "preflight", ...contextArgs, "--source-media-id", "photo-1", "--profile", "unknown"]), /Profil Vectorize inconnu/);
  assert.throws(() => parseArgs(["--action", "preflight", ...contextArgs, "--source-media-id", "photo-1", "--prompt", "x".repeat(601)]), /600 caractères/);
  assert.throws(() => parseArgs(["--action", "export", ...contextArgs, "--job-id", "invalid"]), /job Vectorize terminé/);
  assert.throws(() => parseArgs(["--action", "shell", ...contextArgs]), /Action Vectorize attendue/);
  assert.throws(() => parseArgs(["--action", "sources", ...contextArgs, "--unknown", "value"]), /Argument Vectorize refusé/);
});

test("Vectorize runner enforces the exact Desktop project, draft, title and revision", async () => {
  await withDesktopDatabase(async (dataDir) => {
    const expected = { projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", expectedRevision: 4 };
    assert.deepEqual(verifyDesktopLinkAt(dataDir, expected), { ...expected });
    assert.throws(() => verifyDesktopLinkAt(dataDir, { ...expected, draftId: "other-draft" }), /liaison Desktop\/CapCut/);
    assert.throws(() => verifyDesktopLinkAt(dataDir, { ...expected, projectTitle: "Projet A similaire" }), /titres.*exactement/);
    assert.throws(() => verifyDesktopLinkAt(dataDir, { ...expected, expectedRevision: 3 }), /révision.*changé/);
  });
});

test("Vectorize preflight can match the decoded Pillow format against the selected file extension", () => {
  assert.equal(sourceImageFormatMatchesPath("photo.jpg", "JPEG"), true);
  assert.equal(sourceImageFormatMatchesPath("photo.jpeg", "JPEG"), true);
  assert.equal(sourceImageFormatMatchesPath("photo.webp", "WEBP"), true);
  assert.equal(sourceImageFormatMatchesPath("photo.png", "JPEG"), false);
  assert.equal(sourceImageFormatMatchesPath("photo.bmp", "PNG"), false);
});

test("Vectorize actions keep rendering and CapCut export behind Desktop approval and resource leases", () => {
  const preflight = getAgentScript("vectorize.preflight");
  const render = getAgentScript("vectorize.run");
  const exportTrack = getAgentScript("vectorize.export");
  assert.ok(preflight && render && exportTrack);
  assert.equal(preflight.risk, "read");
  assert.equal(preflight.desktopApprovalOnly, undefined);
  assert.equal(render.desktopApprovalOnly, true);
  assert.equal(render.gracefulCancellation, true);
  assert.deepEqual(render.resources, { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });
  assert.equal(exportTrack.desktopApprovalOnly, true);
  assert.deepEqual(exportTrack.resources, { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] });
  assert.ok(render.inputs.some((input) => input.id === "expectedRevision" && input.hidden));
});

test("Vectorize cancellation reaches the persistent job and its child process tree", async () => {
  const [runner, service] = await Promise.all([
    readFile(new URL("../tools/vectorize-native-runner.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/vectorize-service.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(runner, /TRACK_AGENT_CANCEL_FILE/u);
  assert.match(runner, /cancelVectorizeJob\(created\.jobId, ownerId\)/u);
  assert.match(service, /export async function cancelVectorizeJob/u);
  assert.match(service, /jobControllers\.get\(jobId\)/u);
  assert.match(service, /terminateProcessTree\(child\)/u);
});

const publishedFileNames = ["source.jpg", "traced.svg", "cleaned.svg", "optimized.svg", "output.mp4", "report.json", ...Array.from({ length: 9 }, (_, index) => `pose-${index + 1}.png`)];

async function withPublicationFixture(callback, { badSource = false } = {}) {
  const temporary = await mkdtemp(path.join(tmpdir(), "track-content-vectorize-publish-"));
  const dataDir = path.join(temporary, "desktop-data");
  const jobRoot = path.join(temporary, "jobs");
  const sourceDirectory = path.join(temporary, "job-files");
  await mkdir(sourceDirectory, { recursive: true });
  const sourceBytes = badSource ? Buffer.from("not a jpeg") : Buffer.from([0xff, 0xd8, 0xff, 0x01, 0x02]);
  const inputs = new Map([
    ["source.png", sourceBytes], ["traced.svg", Buffer.from("<svg id=\"traced\"/>")],
    ["cleaned.svg", Buffer.from("<svg id=\"cleaned\"/>")], ["optimized.svg", Buffer.from("<svg id=\"optimized\"/>")],
    ["output.mp4", Buffer.from("fake mp4")], ["report.json", Buffer.from(JSON.stringify({ downloadUrls: { private: "remove" }, source: "job" }))],
    ...Array.from({ length: 9 }, (_, index) => [`pose-${index + 1}-1080x1920.png`, Buffer.from(`pose-${index + 1}`)]),
  ]);
  const files = new Map();
  for (const [name, bytes] of inputs) {
    const filePath = path.join(sourceDirectory, name);
    await writeFile(filePath, bytes);
    files.set(name, { filePath, size: bytes.length, contentType: name === "source.png" ? "image/jpeg" : name.endsWith(".svg") ? "image/svg+xml" : name.endsWith(".mp4") ? "video/mp4" : name.endsWith(".json") ? "application/json" : "image/png" });
  }
  const job = {
    status: "completed", jobId: "123e4567-e89b-12d3-a456-426614174000", projectId: "project-a", projectTitle: "Projet A", draftId: "draft-a",
    expectedRevision: 4, sourceMediaId: "photo-1", sourceMimeType: "image/jpeg", profile: "logo", prompt: "Logo net",
    promptSha256: createHash("sha256").update("Logo net").digest("hex"), sourceSha256: createHash("sha256").update(sourceBytes).digest("hex"),
    completedAt: "2026-10-07T12:00:00.000Z", ownerId: "track-content-desktop:project-a", colors: [], traced: {}, cleaned: {}, optimized: {}, mp4: {},
  };
  const getJobFile = async (_jobId, name) => files.get(name) || null;
  const previousRoot = process.env.TRACK_VECTORIZE_ROOT;
  process.env.TRACK_VECTORIZE_ROOT = jobRoot;
  try { await callback({ temporary, dataDir, jobRoot, sourceDirectory, files, job, getJobFile }); }
  finally {
    if (previousRoot === undefined) delete process.env.TRACK_VECTORIZE_ROOT;
    else process.env.TRACK_VECTORIZE_ROOT = previousRoot;
    await rm(temporary, { recursive: true, force: true });
  }
}

test("Vectorize publication writes exact manifest, MIME, hashes and a project-linked receipt; repeats are idempotent", async () => {
  await withPublicationFixture(async ({ dataDir, job, getJobFile }) => {
    const receipt = await copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile });
    assert.equal(receipt.projectId, "project-a");
    assert.equal(receipt.projectTitle, "Projet A");
    assert.equal(receipt.draftId, "draft-a");
    assert.equal(receipt.expectedRevision, 4);
    const resultDirectory = receipt.resultDirectory;
    assert.equal(receipt.artifacts.find((artifact) => artifact.name === "source.jpg").mimeType, "image/jpeg");
    assert.equal(receipt.artifacts.find((artifact) => artifact.name === "source.jpg").sha256, job.sourceSha256);
    assert.deepEqual((await readdir(resultDirectory)).sort(), [...publishedFileNames, "desktop-receipt.json"].sort());
    const report = JSON.parse(await readFile(path.join(resultDirectory, "report.json"), "utf8"));
    const projection = receipt.artifacts.filter(({ name }) => name !== "report.json").map(({ name, storageRef, mimeType, sha256, sizeBytes }) => ({ name, storageRef, mimeType, sha256, sizeBytes }));
    assert.deepEqual(report.desktopArtifacts, projection);
    assert.equal(Object.hasOwn(report, "downloadUrls"), false);
    for (const artifact of receipt.artifacts) {
      const bytes = await readFile(artifact.storageRef);
      assert.equal(artifact.sizeBytes, bytes.length);
      assert.equal(artifact.sha256, createHash("sha256").update(bytes).digest("hex"));
    }
    await writeFile(path.join(resultDirectory, "desktop-receipt.json.123e4567-e89b-12d3-a456-426614174000.pending"), "interrupted receipt write");
    const repeated = await copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile: async () => { throw new Error("une source publiée ne doit pas être redemandée"); } });
    assert.deepEqual(repeated, receipt);
    assert.deepEqual((await readdir(resultDirectory)).sort(), [...publishedFileNames, "desktop-receipt.json"].sort());
  });
});

test("Vectorize publication can resume after an interrupted copy without leaving a valid partial receipt", async () => {
  await withPublicationFixture(async ({ dataDir, jobRoot, job, files, getJobFile }) => {
    const brokenFiles = new Map(files);
    brokenFiles.set("traced.svg", { ...brokenFiles.get("traced.svg"), filePath: path.join(jobRoot, "missing-traced.svg") });
    const failingGetter = async (_jobId, name) => brokenFiles.get(name) || null;
    await assert.rejects(copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile: failingGetter }));
    const resultDirectory = path.join(dataDir, "artifacts", "vectorize", createHash("sha256").update(job.projectId).digest("hex").slice(0, 24), job.jobId);
    assert.ok((await readdir(resultDirectory)).includes("source.jpg"));
    assert.ok(!(await readdir(resultDirectory)).includes("desktop-receipt.json"));
    const receipt = await copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile });
    assert.equal(receipt.status, "completed");
    assert.deepEqual((await readdir(resultDirectory)).sort(), [...publishedFileNames, "desktop-receipt.json"].sort());
  });
});

test("Vectorize publication repairs changed bytes only after invalidating the prior receipt", async () => {
  await withPublicationFixture(async ({ dataDir, job, getJobFile }) => {
    const first = await copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile });
    const traced = first.artifacts.find((artifact) => artifact.name === "traced.svg");
    await writeFile(traced.storageRef, "tampered");
    const repaired = await copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile });
    assert.equal(repaired.artifacts.find((artifact) => artifact.name === "traced.svg").sha256, createHash("sha256").update(await readFile(traced.storageRef)).digest("hex"));
    assert.equal(JSON.parse(await readFile(path.join(repaired.resultDirectory, "desktop-receipt.json"), "utf8")).status, "completed");
  });
});

test("Vectorize publication rejects a source whose bytes contradict its MIME and extension", async () => {
  await withPublicationFixture(async ({ dataDir, job, getJobFile }) => {
    await assert.rejects(copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile }), /type MIME, son extension ou son empreinte/u);
    const resultDirectory = path.join(dataDir, "artifacts", "vectorize", createHash("sha256").update(job.projectId).digest("hex").slice(0, 24), job.jobId);
    assert.ok(!(await readdir(resultDirectory)).includes("desktop-receipt.json"));
  }, { badSource: true });
});

test("Vectorize publication refuses symbolic-link artifacts without writing through them", async (t) => {
  await withPublicationFixture(async ({ temporary, dataDir, job, getJobFile }) => {
    const projectKey = createHash("sha256").update(job.projectId).digest("hex").slice(0, 24);
    const resultDirectory = path.join(dataDir, "artifacts", "vectorize", projectKey, job.jobId);
    await mkdir(resultDirectory, { recursive: true });
    const outsidePath = path.join(temporary, "outside.jpg");
    const linkedPath = path.join(resultDirectory, "source.jpg");
    await writeFile(outsidePath, "must remain untouched");
    try {
      await symlink(outsidePath, linkedPath);
    } catch (error) {
      if (["EPERM", "EACCES", "UNKNOWN"].includes(error?.code)) {
        t.skip(`La création de liens symboliques n’est pas autorisée ici (${error.code}).`);
        return;
      }
      throw error;
    }
    await assert.rejects(copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile }), /n’est pas un fichier normal/u);
    assert.equal(await readFile(outsidePath, "utf8"), "must remain untouched");
    assert.equal((await readdir(resultDirectory)).includes("desktop-receipt.json"), false);
  });
});

test("Vectorize publication rejects a linked ancestor before creating anything outside the Desktop library", async (t) => {
  await withPublicationFixture(async ({ temporary, dataDir, job, getJobFile }) => {
    await mkdir(dataDir, { recursive: true });
    const outsidePath = path.join(temporary, "outside-results");
    const linkedPath = path.join(dataDir, "artifacts");
    await mkdir(outsidePath);
    try {
      await symlink(outsidePath, linkedPath, "junction");
    } catch (error) {
      if (["EPERM", "EACCES", "UNKNOWN"].includes(error?.code)) {
        t.skip(`La création de liens symboliques n’est pas autorisée ici (${error.code}).`);
        return;
      }
      throw error;
    }
    await assert.rejects(copyVerifiedOutputs(job, dataDir, job.projectId, { getJobFile }), /lien ou un élément non-dossier/u);
    assert.deepEqual(await readdir(outsidePath), []);
  });
});
