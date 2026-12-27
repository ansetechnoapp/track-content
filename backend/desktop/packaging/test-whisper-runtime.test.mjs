import test from "node:test";
import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, mkdir, readFile, stat } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const packageRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT || "";
async function hashFile(filename) {
  const hash = createHash("sha256");
  for await (const bytes of createReadStream(filename)) hash.update(bytes);
  return hash.digest("hex");
}

test("bundled Whisper and VAD load the packaged models outside the repository", {
  skip: !packageRoot || !process.env.TRACK_CONTENT_DESKTOP_DATA_DIR,
  timeout: 600_000,
}, async () => {
  const { runLocalCommand } = await import(pathToFileURL(path.join(packageRoot, "tools/local-process.mjs")));
  const provenance = JSON.parse((await readFile(path.join(packageRoot, "models/models-provenance.json"), "utf8")).replace(/^\uFEFF/u, ""));
  assert.equal(provenance.schemaVersion, 1);
  assert.equal(provenance.source, "existing-local-project-models");
  assert.equal(provenance.files.length, 2);
  for (const model of provenance.files) {
    const filename = path.resolve(packageRoot, model.path);
    assert.equal(path.dirname(filename), path.resolve(packageRoot, "models"));
    assert.equal((await stat(filename)).size, model.sizeBytes);
    assert.equal(await hashFile(filename), model.sha256);
  }
  const runtime = path.join(packageRoot, "runtime");
  const whisper = path.join(packageRoot, "tools/whisper/Release/whisper-cli.exe");
  const model = path.join(packageRoot, "models/ggml-base.bin");
  const vad = path.join(packageRoot, "models/ggml-silero-v6.2.0.bin");
  await access(whisper);
  const additionalEnv = {
    PATH: [runtime, process.env.PATH || ""].join(path.delimiter),
    WHISPER_CPP_BIN: "", WHISPER_MODEL_PATH: "", WHISPER_VAD_MODEL_PATH: "",
  };
  const help = await runLocalCommand(whisper, ["--help"], { additionalEnv, timeoutMs: 20_000 });
  assert.equal(help.code, 0, help.stderr);
  assert.match(help.stderr + help.stdout, /--vad-model/u);
  const output = path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, "runtime-validation", `whisper-${randomUUID()}`);
  await mkdir(output, { recursive: true });
  const source = path.join(output, "silence.wav");
  const encoded = await runLocalCommand(path.join(runtime, "ffmpeg.exe"), ["-v", "error", "-f", "lavfi", "-i", "anullsrc=r=16000:cl=mono", "-t", "2", "-threads", "2", "-c:a", "pcm_s16le", source], {
    additionalEnv, resources: { memoryMiB: 256, cpuThreads: 2, locks: [] },
  });
  assert.equal(encoded.code, 0, encoded.stderr);
  const sourceHash = await hashFile(source);
  const resources = { memoryMiB: 6144, cpuThreads: 2, locks: ["heavy-render"] };
  const commonArgs = ["--model", model, "--file", source, "--language", "fr", "--threads", "2", "--no-gpu"];
  const decoded = await runLocalCommand(whisper, [...commonArgs, "--output-json", "--output-file", path.join(output, "transcription")], {
    cwd: process.cwd(), additionalEnv, resources, timeoutMs: 240_000,
  });
  assert.equal(decoded.code, 0, decoded.stderr);
  const report = JSON.parse(await readFile(path.join(output, "transcription.json"), "utf8"));
  assert.ok(Array.isArray(report.transcription), "Whisper must produce a structured result");
  const vadDecoded = await runLocalCommand(whisper, [...commonArgs, "--vad", "--vad-model", vad], {
    cwd: process.cwd(), additionalEnv, resources, timeoutMs: 240_000,
  });
  assert.equal(vadDecoded.code, 0, vadDecoded.stderr);
  assert.match(vadDecoded.stderr + vadDecoded.stdout, /VAD model/iu);
  assert.equal(await hashFile(source), sourceHash);
  for (const entry of provenance.files) assert.equal(await hashFile(path.join(packageRoot, entry.path)), entry.sha256);
  console.log(JSON.stringify({ schemaVersion: 1, test: "installed-whisper-models", modelsVerified: 2,
    modelLoading: "passed", vadLoading: "passed", inputUnchanged: true, guiSpeechWorkflowTested: false, peakMemoryMeasured: false }));
});
