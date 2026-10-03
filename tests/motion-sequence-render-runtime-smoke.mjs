import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { spawn } from "node:child_process";
import { access, mkdir, mkdtemp, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const RUNNER = path.join(PROJECT_ROOT, "tools", "motion-sequence-desktop-runner.mjs");
const PROJECT_ID = "motion-runtime-smoke";

function startProcess(executable, args, env, timeoutMs = 15 * 60 * 1000) {
  let resolveCompletion;
  let rejectCompletion;
  const completion = new Promise((resolve, reject) => { resolveCompletion = resolve; rejectCompletion = reject; });
  const child = spawn(executable, args, { cwd: PROJECT_ROOT, env, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    let stdout = "";
    let stderr = "";
    child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
    child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
    const timer = setTimeout(() => child.kill(), timeoutMs);
    child.once("error", (error) => { clearTimeout(timer); rejectCompletion(error); });
    child.once("close", (code, signal) => {
      clearTimeout(timer);
      resolveCompletion({ code, signal, stdout, stderr });
    });
  return { child, completion };
}

function runProcess(executable, args, env, timeoutMs = 15 * 60 * 1000) {
  return startProcess(executable, args, env, timeoutMs).completion;
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitForRegisteredChild(schedulerRoot, parentPid, completion) {
  const deadline = Date.now() + 120_000;
  const leasesDirectory = path.join(schedulerRoot, "leases");
  while (Date.now() < deadline) {
    let entries = [];
    try { entries = await readdir(leasesDirectory); }
    catch (error) { if (error.code !== "ENOENT") throw error; }
    for (const entry of entries.filter((name) => name.endsWith(".json"))) {
      try {
        const lease = JSON.parse(await readFile(path.join(leasesDirectory, entry), "utf8"));
        const childPids = (lease.pids || [lease.pid]).filter((pid) => pid !== parentPid);
        if (childPids.length) return { lease, childPids };
      } catch { /* The scheduler atomically replaces lease files; retry on a race. */ }
    }
    const state = await Promise.race([completion.then((result) => ({ done: true, result })), delay(100).then(() => ({ done: false }))]);
    if (state.done) {
      const details = [state.result.stderr && `stderr:\n${state.result.stderr.slice(-2400)}`, state.result.stdout && `stdout:\n${state.result.stdout.slice(-1600)}`].filter(Boolean).join("\n");
      throw new Error(`Le runner a terminé avant d’inscrire un enfant au scheduler (code ${state.result.code}).${details ? `\n${details}` : ""}`);
    }
  }
  throw new Error("Aucun PID enfant Remotion/FFmpeg n’a été inscrit au bail du scheduler en 120 secondes.");
}

function lastJsonWithFormat(output, format) {
  const line = output.split(/\r?\n/).reverse().find((item) => item.startsWith("{") && item.includes(`"format":"${format}"`));
  if (!line) throw new Error(`Le processus n’a pas renvoyé de reçu JSON ${format}. Sortie : ${output.slice(-1600)}`);
  return JSON.parse(line);
}

test("Desktop runtime renders a small offline Motion WebM and verifies the installed output", async () => {
  const runtimeDirectory = process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR;
  assert.ok(runtimeDirectory, "Le test du paquet doit définir TRACK_CONTENT_DESKTOP_RUNTIME_DIR.");
  const ffprobePath = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || path.join(runtimeDirectory, "ffprobe.exe");
  const ffmpegPath = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || "";
  const browserPath = process.env.TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH || path.join(runtimeDirectory, "hyperframes", "chrome", "chrome-headless-shell.exe");
  await Promise.all([access(ffprobePath), access(browserPath)]);

  const sandbox = await mkdtemp(path.join(os.tmpdir(), "track-motion-runtime-smoke-"));
  const localAppData = path.join(sandbox, "LocalAppData");
  const dataRoot = path.join(localAppData, "TrackContent", "Desktop");
  const inputRoot = path.join(dataRoot, "agent-inputs");
  await mkdir(inputRoot, { recursive: true });
  const requestId = randomUUID();
  const requestPath = path.join(inputRoot, `motion-${requestId}.json`);
  const request = {
    format: "track-content-motion-sequence-render-v1",
    schema_version: 1,
    request_id: requestId,
    project_id: PROJECT_ID,
    expected_revision: 0,
    snapshot: {
      schema_version: 1,
      project_id: PROJECT_ID,
      selected_key: "intro",
      montage: [],
      format: "9:16",
      active_view: "editor",
      drafts: {
        intro: {
          values: { eyebrow: "RUNTIME TEST", headline: "WEBM LOCAL", support: "Aucun accès réseau" },
      duration: 3,
          style_variant: 1,
          palette_index: 0,
          font: "Space Grotesk",
          background_mode: "gradient",
          background_color: "#080a12",
          accent_color: "#ff385c",
          secondary_color: "#00d4ff",
          animation_mode: "smooth",
          intensity: 72,
          transparent: false,
          image: null,
          video: null,
          audio: null,
        },
      },
    },
  };
  await writeFile(requestPath, JSON.stringify(request), { flag: "wx" });
  const env = {
    ...process.env,
    LOCALAPPDATA: localAppData,
    TRACK_AGENT_ARTIFACT_PROJECT_ID: PROJECT_ID,
    TRACK_CONTENT_DESKTOP_RUNTIME_DIR: runtimeDirectory,
    TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH: browserPath,
    TRACK_CONTENT_RESOURCE_SCHEDULER_DIR: path.join(sandbox, "resource-scheduler"),
  };
  if (ffprobePath) env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH = ffprobePath;
  if (ffmpegPath) env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH = ffmpegPath;
  try {
    const preflightProcess = await runProcess(process.execPath, [RUNNER, "--preflight-only", "--request", requestPath], env);
    assert.equal(preflightProcess.code, 0, `Le précontrôle a échoué : ${preflightProcess.stderr}`);
    const preflight = lastJsonWithFormat(preflightProcess.stdout, "track-content-motion-sequence-preflight-v1");
    assert.equal(preflight.ready, true);
    assert.equal(preflight.frame_count, 90);
    assert.equal(preflight.duration_seconds, 3);
    assert.match(preflight.request_sha256, /^[a-f0-9]{64}$/u);
    assert.match(preflight.snapshot_sha256, /^[a-f0-9]{64}$/u);
    assert.equal(preflight.width, 720);
    assert.equal(preflight.height, 1280);
    assert.ok(preflight.capabilities.ffprobe);

    const renderTask = startProcess(process.execPath, [RUNNER, "--request", requestPath, "--preflight-request-sha256", preflight.request_sha256], env);
    const schedulerChild = await waitForRegisteredChild(env.TRACK_CONTENT_RESOURCE_SCHEDULER_DIR, renderTask.child.pid, renderTask.completion);
    assert.ok(schedulerChild.childPids.length >= 1, "Le scheduler doit enregistrer Chromium ou FFmpeg sous le bail partagé.");
    assert.ok(schedulerChild.lease.resources.locks.includes("heavy-render"));
    const renderProcess = await renderTask.completion;
    assert.equal(renderProcess.code, 0, `Le rendu a échoué : ${renderProcess.stderr.slice(-2400)}`);
    const receipt = lastJsonWithFormat(renderProcess.stdout, "track-content-motion-sequence-render-v1");
    assert.equal(receipt.request_id, requestId);
    assert.equal(receipt.project_id, PROJECT_ID);
    assert.equal(receipt.mime_type, "video/webm");
    assert.equal(receipt.width, 720);
    assert.equal(receipt.height, 1280);
    assert.equal(receipt.fps, 30);
    assert.equal(receipt.frame_count, 90);
    assert.equal(receipt.duration_seconds, 3);
    assert.equal(receipt.request_sha256, preflight.request_sha256);
    assert.equal(receipt.snapshot_sha256, preflight.snapshot_sha256);
    assert.ok(receipt.resources.memoryMiB >= 4096);
    assert.ok(receipt.resources.cpuThreads >= 3);
    assert.ok(receipt.resources.locks.includes("heavy-render"));
    assert.equal(path.basename(receipt.file_path), receipt.file_name);
    const outputInfo = await stat(receipt.file_path);
    assert.equal(outputInfo.size, receipt.size_bytes);
    const bytes = await readFile(receipt.file_path);
    assert.equal(createHash("sha256").update(bytes).digest("hex"), receipt.sha256);

    const probe = await runProcess(ffprobePath, [
      "-v", "error", "-count_frames", "-show_entries",
      "stream=codec_type,codec_name,width,height,avg_frame_rate,nb_read_frames:format=duration",
      "-of", "json", receipt.file_path,
    ], env, 5 * 60 * 1000);
    assert.equal(probe.code, 0, `FFprobe a refusé la sortie : ${probe.stderr}`);
    const metadata = JSON.parse(probe.stdout);
    const video = metadata.streams.find((stream) => stream.codec_type === "video");
    assert.equal(video.codec_name, "vp8");
    assert.equal(video.width, 720);
    assert.equal(video.height, 1280);
    assert.equal(video.nb_read_frames, "90");
    assert.equal(video.avg_frame_rate, "30/1");
    assert.ok(Math.abs(Number(metadata.format.duration) - 3) <= 1 / 30);

    const temporaryWork = path.join(dataRoot, "work", "motion-sequence", requestId);
    await assert.rejects(stat(temporaryWork), { code: "ENOENT" }, "Le dossier de travail Remotion doit être nettoyé après le rendu.");

    const cancelRequestId = randomUUID();
    const cancelRequestPath = path.join(inputRoot, `motion-${cancelRequestId}.json`);
    const cancelRequest = structuredClone(request);
    cancelRequest.request_id = cancelRequestId;
    cancelRequest.snapshot.drafts.intro.duration = 8;
    await writeFile(cancelRequestPath, JSON.stringify(cancelRequest), { flag: "wx" });
    const cancellationMarker = path.join(sandbox, "cancel-motion-render");
    const cancelEnv = { ...env, TRACK_AGENT_CANCEL_FILE: cancellationMarker };
    const cancelPreflightProcess = await runProcess(process.execPath, [RUNNER, "--preflight-only", "--request", cancelRequestPath], env);
    assert.equal(cancelPreflightProcess.code, 0, `Le précontrôle avant annulation a échoué : ${cancelPreflightProcess.stderr}`);
    const cancelPreflight = lastJsonWithFormat(cancelPreflightProcess.stdout, "track-content-motion-sequence-preflight-v1");
    const cancellationTask = startProcess(process.execPath, [RUNNER, "--request", cancelRequestPath, "--preflight-request-sha256", cancelPreflight.request_sha256], cancelEnv);
    const cancellationChild = await waitForRegisteredChild(env.TRACK_CONTENT_RESOURCE_SCHEDULER_DIR, cancellationTask.child.pid, cancellationTask.completion);
    assert.ok(cancellationChild.childPids.length >= 1);
    await writeFile(cancellationMarker, "cancel\n", { flag: "wx" });
    const cancelled = await cancellationTask.completion;
    assert.notEqual(cancelled.code, 0, "Une annulation demandée doit arrêter le rendu.");
    const projectHash = createHash("sha256").update(PROJECT_ID).digest("hex").slice(0, 24);
    const cancelledOutput = path.join(dataRoot, "artifacts", "motion-sequence-renders", projectHash, `render-${cancelRequestId}`);
    const cancelledWork = path.join(dataRoot, "work", "motion-sequence", cancelRequestId);
    await assert.rejects(stat(cancelledOutput), { code: "ENOENT" }, "L’annulation doit supprimer les fichiers de sortie partiels.");
    await assert.rejects(stat(cancelledWork), { code: "ENOENT" }, "L’annulation doit supprimer le dossier de travail.");
    const remainingLeases = await readdir(path.join(env.TRACK_CONTENT_RESOURCE_SCHEDULER_DIR, "leases"));
    assert.deepEqual(remainingLeases, [], "Le bail partagé doit être libéré après l’annulation.");
  } finally {
    await rm(sandbox, { recursive: true, force: true });
  }
});
