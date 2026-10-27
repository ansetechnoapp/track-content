import { randomUUID } from "node:crypto";
import { spawn, spawnSync } from "node:child_process";
import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const proofDir = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(proofDir, "../../..");
const executable = path.join(repositoryRoot, "native/track-content-desktop/target/debug/track-content-desktop-agent-update.exe");
const runner = path.join(repositoryRoot, "tools/studio-composition-render.mjs");
const inputArgs = process.argv.slice(2);
let desktopSessionId = process.env.TRACK_CONTENT_DESKTOP_SESSION_ID || "";
const sessionIndex = inputArgs.indexOf("--session-id");
if (sessionIndex >= 0) {
  desktopSessionId = inputArgs[sessionIndex + 1] || "";
  inputArgs.splice(sessionIndex, 2);
}
if (desktopSessionId && !/^[a-zA-Z0-9._:-]{1,160}$/u.test(desktopSessionId)) {
  throw new Error("L’identifiant de session Desktop est invalide.");
}
const [projectId, compositionId, ...rangeArgs] = inputArgs;
if (!projectId || !compositionId) {
  throw new Error("Usage: node capture-cef-preview.mjs <project-id> <composition-id> [start-us end-us [frame-times-json]] [--session-id <session-id>]");
}
const integer = (value, fallback) => {
  if (value === undefined) return fallback;
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed)) throw new Error("Les temps doivent être des entiers en microsecondes.");
  return parsed;
};
const startUs = integer(rangeArgs[0], 0);
const endUs = integer(rangeArgs[1], 6_000_000);
const frameTimesUs = rangeArgs[2] ? JSON.parse(rangeArgs[2]) : [2_500_000, 4_200_000, 5_000_000];
if (!Array.isArray(frameTimesUs) || frameTimesUs.some((value) => !Number.isSafeInteger(value))) {
  throw new Error("frame-times-json doit être un tableau d’entiers en microsecondes.");
}

const shown = spawnSync(executable, ["editing-studio", "timeline", "show", projectId, compositionId], {
  cwd: repositoryRoot,
  encoding: "utf8",
  windowsHide: true,
});
if (shown.status !== 0) throw new Error(shown.stderr || "Impossible de lire la composition ciblée.");
const composition = JSON.parse(shown.stdout).composition;
if (composition.project_id !== projectId || composition.composition_id !== compositionId) {
  throw new Error("La composition lue ne correspond pas aux identifiants demandés.");
}
const firstAsset = composition.assets?.[0];
if (!firstAsset?.path) throw new Error("Cette preuve a besoin d’un clip média local dans la composition.");
const compositionRoot = path.dirname(path.dirname(firstAsset.path));
const runId = randomUUID();
const previewDir = path.join(compositionRoot, "previews", runId);
await mkdir(previewDir, { recursive: true });
const manifestPath = path.join(previewDir, `.${runId}.manifest.json`);
const rawPath = path.join(previewDir, `.${runId}.ivf`);
const outputPath = path.join(previewDir, "preview.mp4");
const reportPath = path.join(previewDir, "report.json");
let completed = false;

try {
  await writeFile(manifestPath, JSON.stringify(composition), { flag: "wx" });
  const args = [
    runner,
    "--manifest", manifestPath,
    "--raw", rawPath,
    "--output", outputPath,
    "--report", reportPath,
    "--run-id", runId,
    "--preview-start-us", String(startUs),
    "--preview-end-us", String(endUs),
    "--preview-frame-times-us", JSON.stringify(frameTimesUs),
  ];
  const rendered = await new Promise((resolve, reject) => {
    const child = spawn(process.execPath, args, {
      cwd: repositoryRoot,
      windowsHide: true,
      env: desktopSessionId
        ? { ...process.env, TRACK_CONTENT_DESKTOP_SESSION_ID: desktopSessionId }
        : process.env,
      stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; process.stdout.write(chunk); });
    child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; process.stderr.write(chunk); });
    child.once("error", reject);
    child.once("close", (status, signal) => resolve({ status, signal, stdout, stderr }));
  });
  if (rendered.status !== 0) throw new Error(`Le rendu CEF a échoué (${rendered.status ?? rendered.signal ?? "interrompu"}).`);
  const report = JSON.parse(await readFile(reportPath, "utf8"));
  completed = true;
  process.stdout.write(JSON.stringify({ previewDir, reportPath, outputPath, report }, null, 2) + "\n");
} finally {
  await rm(manifestPath, { force: true });
  if (!completed) await rm(previewDir, { recursive: true, force: true });
}
