import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import ffmpeg from "ffmpeg-static";
import { parseCaptureRunnerArgs, runContactSheetCli, validateCaptureSource } from "../tools/contact-sheet-native-runner.mjs";
import { getAgentScript, validateAgentScriptInputs } from "../tools/agent-script-registry.mjs";

const resourceMemoryFloorMiB = Number.parseInt(process.env.TRACK_RESOURCE_MIN_FREE_MIB || "8192", 10) + 3072;
const availableThreadBudget = Number.parseInt(process.env.TRACK_RESOURCE_CPU_THREADS || String(Math.max(1, Math.floor(os.availableParallelism() / 2))), 10);

test("contact sheet CLI accepts the complete closed parameter set", () => {
  assert.deepEqual(parseCaptureRunnerArgs([
    "--project-id", "project-a", "--media-id", "media-a", "--mode", "interval", "--interval-seconds", "2", "--captures-per-sheet", "6", "--confirm",
  ]), {
    projectId: "project-a", mediaId: "media-a", mode: "interval", intervalSeconds: 2, capturesPerSheet: 6,
  });
  assert.equal(parseCaptureRunnerArgs([
    "--project-id", "project-a", "--media-id", "media-a", "--mode", "scene", "--interval-seconds", "2", "--captures-per-sheet", "9", "--confirm",
  ]).mode, "scene");
});

test("contact sheet CLI rejects missing, unknown, duplicate, and out-of-range options", () => {
  const required = ["--project-id", "project-a", "--media-id", "media-a", "--mode", "interval", "--interval-seconds", "2", "--captures-per-sheet", "6", "--confirm"];
  assert.throws(() => parseCaptureRunnerArgs(required.slice(2)), /--project-id doit désigner/u);
  assert.throws(() => parseCaptureRunnerArgs([...required, "--input", "C:\\Videos\\rush.mp4"]), /Option inconnue/u);
  assert.throws(() => parseCaptureRunnerArgs([...required, "--mode", "scene"]), /Option répétée/u);
  assert.throws(() => parseCaptureRunnerArgs(required.map((value, index) => index === 7 ? "301" : value)), /0,1 et 300/u);
  assert.throws(() => parseCaptureRunnerArgs([...required.slice(0, 9), "5", "--confirm"]), /4, 6 ou 9/u);
  assert.throws(() => parseCaptureRunnerArgs(required.slice(0, -1)), /--confirm/u);
});

test("contact sheet production entry refuses a direct CLI launch without a Desktop approval receipt", () => {
  const command = [
    "--project-id", "project-a", "--media-id", "media-a", "--mode", "interval",
    "--interval-seconds", "2", "--captures-per-sheet", "6", "--confirm",
  ];
  const result = spawnSync(process.execPath, [path.resolve("tools/contact-sheet-native-runner.mjs"), ...command], {
    encoding: "utf8",
    windowsHide: true,
    env: {
      ...process.env,
      TRACK_AGENT_SCRIPT_RUN_ID: "",
      TRACK_AGENT_SCRIPT_PROJECT_ID: "",
      TRACK_AGENT_SCRIPT_ID: "",
      TRACK_AGENT_DESKTOP_APPROVAL_ID: "",
      TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "",
      TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "",
    },
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /doit être lancé par Track Content Desktop/u);
});

test("registered interval setting preserves the web range and the half-second control increment", () => {
  const script = getAgentScript("video.contact-sheets");
  assert.ok(script);
  assert.equal(script.desktopApprovalOnly, true);
  assert.ok(script.command.args.includes("--confirm"));
  assert.equal(validateAgentScriptInputs(script, {
    projectId: "project-a", mediaId: "media-a", mode: "interval", intervalSeconds: "2.3", capturesPerSheet: "6",
  }).mediaId, "media-a");
  assert.equal(script.inputs.find((input) => input.id === "intervalSeconds").step, 0.5);
  assert.throws(() => validateAgentScriptInputs(script, {
    sourcePath: "C:\\Videos\\rush.mp4", projectId: "project-a", mediaId: "media-a", mode: "interval", intervalSeconds: "2", capturesPerSheet: "6",
  }), /Entrée inconnue/u);
  assert.throws(() => validateAgentScriptInputs(script, {
    projectId: "project-a", mediaId: "media-a", mode: "interval", intervalSeconds: "300.5", capturesPerSheet: "6",
  }), /au plus 300/u);
});

test("contact sheet source preflight accepts a regular file and rejects an empty file", async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-captures-runner-test-"));
  try {
    const source = path.join(directory, "source.mp4");
    await writeFile(source, Buffer.from("small test source"));
    const validated = await validateCaptureSource(source);
    assert.equal(validated.path, source);
    assert.equal(validated.size, 17);

    const empty = path.join(directory, "empty.mp4");
    await writeFile(empty, Buffer.alloc(0));
    await assert.rejects(() => validateCaptureSource(empty), /fichier vidéo est vide/u);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("contact sheet runner renders a resolved CapCut fixture, saves a readable report, and reuses its cache", { timeout: 120_000, skip: os.freemem() < resourceMemoryFloorMiB * 1024 * 1024 || availableThreadBudget < 2 }, async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-captures-e2e-"));
  const originalDataDirectory = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  try {
    const source = path.join(directory, "synthetic-source.mp4");
    const dataDirectory = path.join(directory, "Desktop");
    const generated = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=320x180:rate=2",
      "-t", "2", "-pix_fmt", "yuv420p", source,
    ], { encoding: "utf8", windowsHide: true });
    assert.equal(generated.status, 0, generated.stderr || generated.error?.message);

  const args = ["--project-id", "project-a", "--media-id", "media-a", "--mode", "interval", "--interval-seconds", "1", "--captures-per-sheet", "4", "--confirm"];
    const resolveSource = async () => ({
      projectId: "project-a", draftId: "draft-a", mediaId: "media-a", name: "RUSH ORIGINAL",
      fileName: "synthetic-source.mp4", sourcePath: source, sourceEncoding: "plain", sizeBytes: (await stat(source)).size,
    });
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataDirectory;
    const run = async () => {
      let stdout = "";
      const originalWrite = process.stdout.write;
      process.stdout.write = (chunk) => { stdout += String(chunk); return true; };
      try { await runContactSheetCli(args, { resolveSource }); }
      finally { process.stdout.write = originalWrite; }
      return JSON.parse(stdout);
    };
    const firstOutput = await run();
    assert.equal(firstOutput.format, "track-content-contact-sheets-output");
    assert.equal(firstOutput.cacheHit, false);
    assert.equal(firstOutput.sheetCount, 1);
    const report = JSON.parse(await readFile(firstOutput.reportPath, "utf8"));
    assert.match(report.timelineText, /RUSH/u);
    assert.match(report.aiPrompt, /directeur éditorial/iu);
    assert.equal(report.sheets.length, 1);
    assert.ok((await readFile(report.sheets[0].path)).subarray(0, 2).equals(Buffer.from([0xff, 0xd8])));

    const secondOutput = await run();
    assert.equal(secondOutput.cacheHit, true);
    assert.equal(secondOutput.reportPath, firstOutput.reportPath);
    const cacheEntries = await readdir(path.join(dataDirectory, "artifacts", "captures"));
    assert.equal(cacheEntries.length, 1);
  } finally {
    if (originalDataDirectory === undefined) delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    else process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = originalDataDirectory;
    await rm(directory, { recursive: true, force: true });
  }
});
