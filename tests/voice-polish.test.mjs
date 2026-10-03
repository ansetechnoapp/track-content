import assert from "node:assert/strict";
import { mkdtemp, readFile, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { polishVoiceFile, publishVoiceOutput, resolveFfmpegCommand } from "../tools/voice-polish-core.mjs";

const execFileAsync = promisify(execFile);
const root = fileURLToPath(new URL("..", import.meta.url));
const cli = path.join(root, "tools", "voice-polish.mjs");

test("voice-polish exposes local profiles without a network dependency", async () => {
  const help = await execFileAsync(process.execPath, [cli, "--help"]);
  assert.match(help.stdout, /generated\|recorded/);
  assert.match(help.stdout, /--declip/);
  assert.match(await readFile(path.join(root, "package.json"), "utf8"), /"voice:polish"/);
});

test("voice-polish processes a recorded audio file and writes a report", async () => {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-voice-"));
  const input = path.join(temp, "source.wav");
  const output = path.join(temp, "polished.wav");
  const report = path.join(temp, "polished.json");
  const ffmpeg = resolveFfmpegCommand();

  await execFileAsync(ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "sine=frequency=220:duration=0.8",
    "-c:a", "pcm_s16le", input,
  ]);
  await execFileAsync(process.execPath, [
    cli,
    "--input", input,
    "--output", output,
    "--voice-source", "recorded",
    "--voice-pace", "calm",
    "--declip", "on",
    "--report", report,
    "--force",
  ]);

  assert.ok((await stat(output)).size > 0);
  const reportData = JSON.parse(await readFile(report, "utf8"));
  assert.equal(reportData.source, "recorded");
  assert.equal(reportData.pace, "calm");
  assert.match(reportData.filter, /afftdn/);
  assert.match(reportData.filter, /loudnorm/);
  assert.match(reportData.filter, /adeclip=t=10/);
  assert.equal(reportData.coverage.deClip, "adeclip actif");
  assert.equal(reportData.coverage.deReverb, "non disponible dans le profil FFmpeg actuel");
  assert.ok(reportData.analysis.before);
  assert.ok(reportData.analysis.after);

  const originalOutput = await readFile(output);
  await assert.rejects(execFileAsync(process.execPath, [cli, "--input", input, "--output", output]));
  assert.deepEqual(await readFile(output), originalOutput, "une sortie existante reste inchangée sans --force");
});

test("voice-polish refuses a pre-existing report before writing either output", async () => {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-voice-report-collision-"));
  const input = path.join(temp, "source.wav");
  const output = path.join(temp, "polished.wav");
  const report = path.join(temp, "polished.json");
  const originalReport = Buffer.from("rapport à préserver");
  await writeFile(input, "fixture source");
  await writeFile(report, originalReport);

  await assert.rejects(
    polishVoiceFile({ inputPath: input, outputPath: output, reportPath: report, force: false }),
    /Le rapport existe déjà/,
  );
  assert.deepEqual(await readFile(report), originalReport);
  await assert.rejects(stat(output), { code: "ENOENT" });
});

test("voice-polish publication refuses a destination created after preflight", async () => {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-voice-late-collision-"));
  const temporaryOutput = path.join(temp, "polished.tmp.wav");
  const output = path.join(temp, "polished.wav");
  const originalOutput = Buffer.from("fichier concurrent à préserver");
  await writeFile(temporaryOutput, "nouveau fichier");
  await writeFile(output, originalOutput);

  await assert.rejects(
    publishVoiceOutput(temporaryOutput, output),
    (error) => error?.code === "EEXIST",
  );
  assert.deepEqual(await readFile(output), originalOutput);
  assert.equal(await readFile(temporaryOutput, "utf8"), "nouveau fichier");
});

test("voice-polish rejects Windows paths that differ only by letter case", async (t) => {
  if (process.platform !== "win32") {
    t.skip("les chemins Windows sont insensibles à la casse");
    return;
  }
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-voice-case-alias-"));
  const input = path.join(temp, "source.wav");
  const originalInput = Buffer.from("source à préserver");
  await writeFile(input, originalInput);

  await assert.rejects(
    polishVoiceFile({ inputPath: input, outputPath: input.toUpperCase(), force: false }),
    /deux fichiers différents/,
  );
  assert.deepEqual(await readFile(input), originalInput);
});
