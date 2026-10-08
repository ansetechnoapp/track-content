import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

test("Vectorize service MIME and restart recovery agree with Desktop publication", async () => {
  const temporary = await mkdtemp(path.join(tmpdir(), "track-content-vectorize-service-contract-"));
  const previousRoot = process.env.TRACK_VECTORIZE_ROOT;
  const root = path.join(temporary, "jobs");
  const dataDir = path.join(temporary, "desktop-data");
  process.env.TRACK_VECTORIZE_ROOT = root;
  try {
    const { getVectorizeJob, getVectorizeJobFile } = await import("../tools/vectorize-service.mjs");
    const { copyVerifiedOutputs } = await import("../tools/vectorize-native-runner.mjs");
    const ownerId = "track-content-desktop:project-a";
    const jobId = "123e4567-e89b-12d3-a456-426614174000";
    const interruptedJobId = "123e4567-e89b-12d3-a456-426614174001";
    const jobDirectory = path.join(root, jobId);
    const posesDirectory = path.join(jobDirectory, "poses");
    const sourceBytes = Buffer.from([0xff, 0xd8, 0xff, 0x01, 0x02]);
    const outputs = new Map([
      ["source.png", sourceBytes], ["traced.svg", Buffer.from("<svg id=\"traced\"/>")],
      ["cleaned.svg", Buffer.from("<svg id=\"cleaned\"/>")], ["optimized.svg", Buffer.from("<svg id=\"optimized\"/>")],
      ["output.mp4", Buffer.from("fake mp4")], ["report.json", Buffer.from(JSON.stringify({ status: "completed", downloadUrls: { private: true } }))],
      ...Array.from({ length: 9 }, (_, index) => [`pose-${index + 1}.png`, Buffer.from(`pose-${index + 1}`)]),
    ]);
    await mkdir(posesDirectory, { recursive: true });
    for (const [name, bytes] of outputs) {
      const destination = name.startsWith("pose-") ? path.join(posesDirectory, name) : path.join(jobDirectory, name);
      await writeFile(destination, bytes);
    }
    const job = {
      jobId, projectId: "project-a", ownerId, status: "completed", projectTitle: "Projet A", draftId: "draft-a",
      expectedRevision: 4, sourceMediaId: "photo-1", sourceMimeType: "image/jpeg", profile: "logo", prompt: "Logo net",
      sourceSha256: createHash("sha256").update(sourceBytes).digest("hex"), completedAt: "2026-10-07T12:00:00.000Z",
      createdAt: "2026-10-07T11:00:00.000Z", colors: [], traced: {}, cleaned: {}, optimized: {}, mp4: {}, downloadUrls: {},
    };
    await writeFile(path.join(jobDirectory, "job.json"), `${JSON.stringify(job)}\n`);

    const interruptedDirectory = path.join(root, interruptedJobId);
    await mkdir(interruptedDirectory, { recursive: true });
    const interruptedJob = {
      ...job, jobId: interruptedJobId, status: "rendering", phase: "Export 1080×1920 et 9 poses",
      completedAt: null, sourceMimeType: "image/png", sourceSha256: "0".repeat(64), error: "",
    };
    await writeFile(path.join(interruptedDirectory, "job.json"), `${JSON.stringify(interruptedJob)}\n`);
    await writeFile(path.join(interruptedDirectory, "report.json"), `${JSON.stringify({ status: "completed", error: "", completedAt: "2026-10-07T12:00:00.000Z" })}\n`);

    const source = await getVectorizeJobFile(jobId, "source.png", ownerId);
    assert.equal(source.contentType, "image/jpeg");
    assert.equal(source.fileName, "source.jpg");
    const receipt = await copyVerifiedOutputs(job, dataDir, job.projectId, {
      getJobFile: (requestedJobId, name, requestedOwnerId) => getVectorizeJobFile(requestedJobId, name, requestedOwnerId),
    });
    assert.equal(receipt.artifacts.find((artifact) => artifact.name === "source.jpg").mimeType, "image/jpeg");

    const recovered = await getVectorizeJob(interruptedJobId, ownerId);
    assert.equal(recovered.status, "failed");
    assert.equal(recovered.phase, "Interrompu");
    const repairedReport = await getVectorizeJobFile(interruptedJobId, "report.json", ownerId);
    const report = JSON.parse(await readFile(repairedReport.filePath, "utf8"));
    assert.equal(report.status, "failed");
    assert.equal(report.error, recovered.error);
    assert.equal(report.completedAt, null);
  } finally {
    if (previousRoot === undefined) delete process.env.TRACK_VECTORIZE_ROOT;
    else process.env.TRACK_VECTORIZE_ROOT = previousRoot;
    await rm(temporary, { recursive: true, force: true });
  }
});
