import test from "node:test";
import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rm, stat, writeFile, unlink } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import { spawn } from "node:child_process";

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

test("Studio composition adapter renders its selected HyperFrames engine with mixed audio", {
  skip: !packageRoot || !process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || process.env.TRACK_CONTENT_TEST_STUDIO_HYPERFRAMES !== "1",
  timeout: 1_200_000,
}, async () => {
  const runtime = path.join(packageRoot, "native", "track-content-desktop", "runtime");
  const node = path.join(runtime, "node.exe");
  const ffmpeg = path.join(runtime, "ffmpeg.exe");
  const ffprobe = path.join(runtime, "ffprobe.exe");
  const runner = path.join(packageRoot, "tools", "studio-hyperframes-composition-render.mjs");
  const { runLocalCommand } = await import(pathToFileURL(path.join(packageRoot, "tools", "local-process.mjs")));
  const dataRoot = path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR);
  const fixtureId = randomUUID().replaceAll("-", "").slice(0, 12);
  const projectId = `studio-smoke-${fixtureId}`;
  const compositionId = `composition-${fixtureId}`;
  const compositionRoot = path.join(dataRoot, "editing-studio", projectId, "compositions", compositionId);
  const assetRoot = path.join(compositionRoot, "assets");
  const outputRoot = path.join(compositionRoot, "previews", `run-${fixtureId}`);
  const fixtureProjectRoot = path.dirname(path.dirname(compositionRoot));
  const manifestPath = path.join(compositionRoot, "composition.json");
  const runId = randomUUID();
  const resources = { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] };
  const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const makeAsset = async (assetId, kind, name, filePath, durationUs, width = 0, height = 0) => ({
    asset_id: assetId, kind, name, path: filePath, sha256: sha256(await readFile(filePath)),
    duration_us: durationUs, width, height, fps_num: 30, fps_den: 1, waveform_path: null,
  });
  const runOpenStdin = (command, args, options) => new Promise((resolve, reject) => {
    const child = spawn(command, args, { ...options, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    let stdout = "";
    let stderr = "";
    child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
    child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
    child.once("error", reject);
    child.once("close", (code, signal) => resolve({ code: code ?? -1, signal, stdout, stderr }));
  });

  assert.ok(compositionRoot.length < 220, "fixture paths must stay below Windows legacy path limits");
  await assert.rejects(stat(fixtureProjectRoot), { code: "ENOENT" }, "unique fixture must not exist before setup");
  try {
    await mkdir(assetRoot, { recursive: true });
    await mkdir(outputRoot, { recursive: true });
    const posterPath = path.join(assetRoot, "poster.png");
    const voicePath = path.join(assetRoot, "voice.wav");
    const musicPath = path.join(assetRoot, "music.wav");
    const imageResult = await runLocalCommand(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-filter_threads", "1",
      "-f", "lavfi", "-i", "color=c=0x1b2430:s=1920x1080:d=1",
      "-frames:v", "1", "-threads", "1", posterPath,
    ], { cwd: assetRoot, resources });
    assert.equal(imageResult.code, 0, imageResult.stderr);
    for (const [file, frequency] of [[voicePath, "440"], [musicPath, "220"]]) {
      const audioResult = await runLocalCommand(ffmpeg, [
        "-hide_banner", "-loglevel", "error", "-nostdin", "-filter_threads", "1",
        "-f", "lavfi", "-i", `sine=frequency=${frequency}:sample_rate=48000:duration=2`,
        "-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le", "-threads", "1", file,
      ], { cwd: assetRoot, resources });
      assert.equal(audioResult.code, 0, audioResult.stderr);
    }

    const composition = {
      schema_version: 8,
      composition_id: compositionId,
      project_id: projectId,
      revision: 1,
      name: "Studio HyperFrames smoke",
      width: 1920,
      height: 1080,
      fps_num: 30,
      fps_den: 1,
      render_engine: "hyperframes",
      assets: [
        await makeAsset("poster", "image", "poster.png", posterPath, 2_000_000, 1920, 1080),
        await makeAsset("voice", "audio", "voice.wav", voicePath, 2_000_000),
        await makeAsset("music", "audio", "music.wav", musicPath, 2_000_000),
      ],
      tracks: [
        { track_id: "track-image", name: "Image", locked: false, visible: true, muted: false },
        { track_id: "track-text", name: "Texte", locked: false, visible: true, muted: false },
        { track_id: "track-audio", name: "Son", locked: false, visible: true, muted: false },
      ],
      sequences: [],
      linked_clip_groups: [],
      video_playback_rates: {},
      source_audio_muted_clip_ids: [],
      video_clips: [],
      image_clips: [{ clip_id: "image-1", asset_id: "poster", track_id: "track-image", start_us: 0, duration_us: 2_000_000 }],
      text_clips: [{
        clip_id: "title-1", track_id: "track-text", start_us: 0, duration_us: 2_000_000,
        text: "Studio HyperFrames", font_size_px: 54, color_hex: "#FFFFFF", x_percent: 50, y_percent: 44,
        alignment: "center", bold: true,
      }],
      audio_clips: [
        { clip_id: "voice-1", asset_id: "voice", track_id: "track-audio", kind: "voiceover", start_us: 200_000, source_in_us: 0, duration_us: 1_200_000, gain: 0.8, fade_in_us: 100_000, fade_out_us: 100_000, narration_text: "Studio smoke." },
        { clip_id: "music-1", asset_id: "music", track_id: "track-audio", kind: "music", start_us: 0, source_in_us: 0, duration_us: 2_000_000, gain: 0.2, fade_in_us: 100_000, fade_out_us: 200_000, narration_text: "" },
      ],
      keyframes: [],
      text_audio: {
        script: "Studio HyperFrames",
        script_revision: 1,
        passages: [{
          passage_id: "passage-1", text: "Studio HyperFrames", script_start_char: 0, script_end_char: 18,
          start_us: 200_000, end_us: 1_400_000, timing_source: "imported", intent: "Smoke test",
          accents: [], placement_notes: "", review_state: "in_progress", linked_clip_ids: ["title-1"],
          tokens: [{ token_id: "token-1", text: "Studio", start_us: 200_000, end_us: 700_000, timing_source: "imported", group_id: null }],
          source_outdated: false, timeline_outdated: false, timeline_changed_clip_ids: [],
        }],
        treatments: [],
        decorations: [],
        animations: [],
        audio: [
          { clip_id: "voice-1", envelope: [], anchor: { kind: "token", passage_id: null, token_id: "token-1", event: null, time_us: null, offset_us: 0 }, ducking: null },
          { clip_id: "music-1", envelope: [{ time_us: 0, gain: 1 }, { time_us: 2_000_000, gain: 0.8 }], anchor: null,
            ducking: { voice_clip_ids: ["voice-1"], target_gain: 0.35, attack_us: 100_000, release_us: 200_000 } },
        ],
        reviews: [],
        creative: { intention: "Qualification locale", pack_id: null, constraints: [], cost_profile: "cinematic" },
        motion_elements: [{
          element_id: "badge-1", label: "Badge de test",
          anchor: { kind: "clip", clip_id: "title-1", passage_id: null, token_id: null, start_us: null, end_us: null, offset_us: 0 },
          style: { kind: "badge", text: "SMOKE", color_hex: "#FF6B6B", text_color_hex: "#101014", font_size_px: 30, padding_px: 12, radius_px: 10, corner: "top_right" },
          x_percent: 78, y_percent: 20, keys: [], note: "Fixture uniquement",
        }],
      },
      created_at_ms: Date.now(),
      updated_at_ms: Date.now(),
    };
    await writeFile(manifestPath, JSON.stringify(composition, null, 2) + "\n", { flag: "wx" });
    const rawPath = path.join(outputRoot, "preview.h264");
    const outputPath = path.join(outputRoot, "preview.mp4");
    const reportPath = path.join(outputRoot, "receipt.json");
    const env = {
      ...process.env,
      TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot,
      TRACK_CONTENT_DESKTOP_RUNTIME_DIR: runtime,
      TRACK_CONTENT_DESKTOP_NODE: node,
      TRACK_CONTENT_DESKTOP_FFMPEG_PATH: ffmpeg,
      USERPROFILE: process.env.USERPROFILE || path.dirname(path.dirname(dataRoot)),
    };
    const rendered = await runOpenStdin(node, [runner,
      "--manifest", manifestPath, "--raw", rawPath, "--output", outputPath, "--report", reportPath,
      "--run-id", runId, "--preview-start-us", "0", "--preview-end-us", "2000000",
      "--preview-frame-times-us", "[0,1000000]",
    ], { cwd: packageRoot, env });
    assert.equal(rendered.code, 0, rendered.stderr || rendered.stdout);
    const messages = rendered.stdout.trim().split(/\r?\n/u).map((line) => JSON.parse(line));
    assert.equal(messages.find((message) => message.type === "ready")?.engine?.id, "hyperframes");
    assert.equal(messages.find((message) => message.type === "ready")?.engine?.version, "0.8.41");
    assert.equal(messages.at(-1)?.type, "complete");
    const report = JSON.parse(await readFile(reportPath, "utf8"));
    assert.equal(report.engine.id, "hyperframes");
    assert.equal(report.engine.version, "0.8.41");
    assert.deepEqual(report.resolution, { width: 960, height: 540, sourceWidth: 1920, sourceHeight: 1080, renderScale: 0.5 });
    assert.equal(report.frameCount, 60);
    assert.equal(report.audioTracks.length, 2);
    assert.ok(report.supportedFeatures.includes("motion elements"));
    assert.equal(report.targetFrames.length, 2);
    const probe = await runLocalCommand(ffprobe, ["-v", "error", "-show_format", "-show_streams", "-of", "json", outputPath], { resources });
    assert.equal(probe.code, 0, probe.stderr);
    const media = JSON.parse(probe.stdout);
    assert.equal(media.streams.find((stream) => stream.codec_type === "video")?.codec_name, "h264");
    assert.equal(media.streams.find((stream) => stream.codec_type === "audio")?.codec_name, "aac");
    const decoded = await runLocalCommand(ffmpeg, ["-hide_banner", "-loglevel", "error", "-nostdin", "-threads", "1", "-i", outputPath, "-f", "null", "-"], { resources });
    assert.equal(decoded.code, 0, decoded.stderr);
    console.log(JSON.stringify({ schemaVersion: 1, test: "studio-hyperframes-composition-render", engine: report.engine, resolution: report.resolution, frames: report.frameCount, audioTracks: report.audioTracks.length }));
  } finally {
    const root = path.resolve(dataRoot, "editing-studio");
    const target = path.resolve(fixtureProjectRoot);
    assert.equal(target.toLowerCase().startsWith((root + path.sep).toLowerCase()), true, "cleanup target must stay inside Desktop editing-studio");
    await rm(target, { recursive: true, force: true });
  }
});
