import test from "node:test";
import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { readFile, readdir, stat, writeFile, unlink } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { setTimeout as delay } from "node:timers/promises";

const packageRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT || "";
const projectId = "package-smoke";

test("installed HyperFrames renders verifiable MP4/WebM offline and cleans a cancelled render", {
  skip: !packageRoot || !process.env.TRACK_CONTENT_DESKTOP_DATA_DIR,
  timeout: 1_800_000,
}, async () => {
  const { runLocalCommand } = await import(pathToFileURL(path.join(packageRoot, "tools/local-process.mjs")));
  const { getResourceSchedulerStatus } = await import(pathToFileURL(path.join(packageRoot, "tools/resource-scheduler.mjs")));
  const runtime = path.join(packageRoot, "runtime");
  const node = path.join(runtime, "node.exe");
  const runner = path.join(packageRoot, "tools/hyperframes-native-runner.mjs");
  const ffmpeg = path.join(runtime, "ffmpeg.exe");
  const ffprobe = path.join(runtime, "ffprobe.exe");
  const compositionPath = path.join(packageRoot, "resources/hyperframes-lab/index.html");
  const composition = await readFile(compositionPath, "utf8");
  const expectedDuration = Number(composition.match(/data-duration="([\d.]+)"/)?.[1]);
  const expectedWidth = Number(composition.match(/data-width="(\d+)"/)?.[1]);
  const expectedHeight = Number(composition.match(/data-height="(\d+)"/)?.[1]);
  assert.ok(expectedDuration > 0 && expectedWidth > 0 && expectedHeight > 0);
  const additionalEnv = {
    PATH: [runtime, path.join(runtime, "python"), process.env.PATH || ""].join(path.delimiter),
    FFMPEG_BIN: ffmpeg, FFMPEG_PATH: ffmpeg,
    TRACK_CONTENT_DESKTOP_FFMPEG_PATH: ffmpeg,
    TRACK_AGENT_SCRIPT_RUN_ID: `agent-run-${randomUUID()}`,
  };
  const args = [runner, "--project-id", projectId, "--quality", "preview"];
  const preflight = await runLocalCommand(node, [...args, "--action", "preflight"], { additionalEnv });
  assert.equal(preflight.code, 0, preflight.stderr);
  const checks = JSON.parse(preflight.stdout);
  assert.equal(checks.ready, true, JSON.stringify(checks.blockers));
  const resources = { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] };
  let peakRegisteredProcesses = 0;
  let pollFailure;
  let pollBusy = false;
  const interval = setInterval(async () => {
    if (pollBusy) return;
    pollBusy = true;
    try {
      const status = await getResourceSchedulerStatus();
      for (const lease of status.active.filter((item) => item.resources.locks.includes("heavy-render"))) {
        peakRegisteredProcesses = Math.max(peakRegisteredProcesses, lease.pids.length);
      }
    } catch (error) { pollFailure = error; }
    finally { pollBusy = false; }
  }, 400);
  let render;
  try {
    render = await runLocalCommand(node, [...args, "--action", "render"], {
      cwd: process.cwd(), additionalEnv, resources, timeoutMs: 1_200_000,
    });
  } finally { clearInterval(interval); }
  assert.equal(render.code, 0, render.stderr);
  assert.equal(pollFailure, undefined);
  const receipt = JSON.parse(render.stdout.trim().split(/\r?\n/).at(-1));
  assert.equal(receipt.format, "track-content-hyperframes-cli-receipt");
  assert.equal(receipt.projectId, projectId);
  assert.equal(receipt.status, "completed");
  assert.equal(receipt.artifacts.length, 3);
  assert.ok(peakRegisteredProcesses >= 3, `runner and engine children must share the lease: ${peakRegisteredProcesses}`);
  const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const reportBytes = await readFile(receipt.reportPath);
  assert.equal(hash(reportBytes), receipt.sha256);
  const report = JSON.parse(reportBytes);
  assert.equal(report.projectId, projectId);
  for (const artifact of receipt.artifacts) {
    const bytes = await readFile(artifact.storageRef);
    assert.equal(hash(bytes), artifact.sha256);
    assert.equal((await stat(artifact.storageRef)).size, artifact.sizeBytes);
    if (!artifact.mimeType.startsWith("video/")) continue;
    const probe = await runLocalCommand(ffprobe, ["-v", "error", "-show_format", "-show_streams", "-of", "json", artifact.storageRef]);
    assert.equal(probe.code, 0, probe.stderr);
    const info = JSON.parse(probe.stdout);
    const stream = info.streams.find((entry) => entry.codec_type === "video");
    assert.equal(stream.width, expectedWidth);
    assert.equal(stream.height, expectedHeight);
    assert.ok(Math.abs(Number(info.format.duration) - expectedDuration) <= 0.1);
    const decoded = await runLocalCommand(ffmpeg, ["-v", "error", "-threads", "2", "-i", artifact.storageRef, "-frames:v", "3", "-f", "null", "-"], { resources: { memoryMiB: 256, cpuThreads: 2, locks: [] } });
    assert.equal(decoded.code, 0, decoded.stderr);
  }
  const cancelFile = path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, "hyperframes-smoke-cancel.marker");
  const filesBefore = (await readdir(checks.outputDirectory)).sort();
  const cancelRunId = `agent-run-${randomUUID()}`;
  const progressPath = path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, "agent-progress", "hyperframes",
    `${hash(Buffer.from(projectId)).slice(0, 24)}-${cancelRunId}.json`);
  const cancellationAttempt = runLocalCommand(node, [...args, "--action", "render"], {
    resources, timeoutMs: 120_000,
    additionalEnv: { ...additionalEnv, TRACK_AGENT_SCRIPT_RUN_ID: cancelRunId, TRACK_AGENT_CANCEL_FILE: cancelFile },
  }).then((value) => ({ value }), (error) => ({ error }));
  let signalled = false;
  try {
    const deadline = Date.now() + 90_000;
    while (Date.now() < deadline) {
      let progress;
      try { progress = JSON.parse(await readFile(progressPath, "utf8")); }
      catch (error) { if (error.code !== "ENOENT" && !(error instanceof SyntaxError)) throw error; }
      if (progress?.status === "running" && progress.progress > 0.1 && progress.progress < 0.9 &&
          /^(Rendu des images|Encodage WebM)/u.test(progress.phase)) {
        await writeFile(cancelFile, "cancel active engine fixture", { flag: "wx" });
        signalled = true;
        break;
      }
      assert.notEqual(progress?.status, "completed", "engine must be interrupted before completion");
      assert.notEqual(progress?.status, "failed", progress?.error);
      await delay(100);
    }
    assert.equal(signalled, true, "an active rendering phase must precede cancellation");
    const outcome = await cancellationAttempt;
    if (outcome.error) throw outcome.error;
    const cancelled = outcome.value;
    assert.notEqual(cancelled.code, 0);
    assert.match(cancelled.stderr, /annulé/);
    assert.equal(JSON.parse(await readFile(progressPath, "utf8")).status, "cancelled");
    assert.deepEqual((await readdir(checks.outputDirectory)).sort(), filesBefore, "cancelled outputs must be removed, completed outputs preserved");
  } finally {
    if (!signalled) await writeFile(cancelFile, "stop failed cancellation fixture").catch(() => undefined);
    await cancellationAttempt;
    await unlink(cancelFile).catch((error) => { if (error.code !== "ENOENT") throw error; });
  }
  assert.equal(await readFile(compositionPath, "utf8"), composition);
  const elapsedMs = Date.parse(report.completedAt) - Date.parse(report.startedAt);
  assert.ok(elapsedMs >= 0);
  assert.equal((await getResourceSchedulerStatus()).active.length, 0);
  console.log(JSON.stringify({ schemaVersion: 1, test: "installed-hyperframes-render", startedAt: report.startedAt,
    completedAt: report.completedAt, elapsedMs, peakRegisteredProcesses, cancellation: "running-engine-passed", verifiedArtifacts: receipt.artifacts.length,
    memoryPeakMeasured: false, guiApprovalTested: false }));
});
