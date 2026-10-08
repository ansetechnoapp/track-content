#!/usr/bin/env node

import { spawnSync } from "node:child_process";
import { lstat, readFile, readdir, rename, rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { assertNoSymlinkPath } from "./project-path-guards.mjs";
import { verifyResourceLease } from "./resource-scheduler.mjs";
import { probeVideo } from "./video-media-probe.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(ROOT, "project");

function parseArgs(argv) {
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!["--project-id", "--source-path", "--output-name"].includes(flag) || !value || value.startsWith("--") || Object.hasOwn(values, flag)) {
      throw new Error("Utilisation : video.reference-contact-sheet --project-id <projectId> [--source-path <chemin-relatif-projet> --output-name <nom.jpg>]");
    }
    values[flag] = value;
  }
  if (!values["--project-id"]) throw new Error("Le projectId Studio est obligatoire.");
  return { projectId: values["--project-id"], sourcePath: values["--source-path"] || "", outputName: values["--output-name"] || "reference-contact-sheet.jpg" };
}

function identityFromInfo(text) {
  const match = (pattern) => text.match(pattern)?.[1]?.trim() || "";
  return {
    localProjectId: match(/^- Identifiant local du dossier\s*:\s*`([^`]+)`/m),
    projectId: match(/^- Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/m),
  };
}

async function resolveProject(projectId) {
  const candidates = [];
  for (const entry of await readdir(PROJECTS_ROOT, { withFileTypes: true })) {
    if (!entry.isDirectory() || entry.isSymbolicLink() || !/^\d{8,}$/u.test(entry.name)) continue;
    const projectDirectory = path.join(PROJECTS_ROOT, entry.name);
    const infoPath = path.join(projectDirectory, "Info.md");
    const infoStat = await lstat(infoPath).catch((error) => error?.code === "ENOENT" ? null : Promise.reject(error));
    if (!infoStat?.isFile() || infoStat.isSymbolicLink()) continue;
    const identity = identityFromInfo(await readFile(infoPath, "utf8"));
    if (identity.projectId === projectId && identity.localProjectId === entry.name) candidates.push(projectDirectory);
  }
  if (candidates.length !== 1) throw new Error("Le projectId doit correspondre à un dossier local unique dans le registre canonique.");
  return assertNoSymlinkPath(PROJECTS_ROOT, candidates[0], "directory", "Dossier-projet");
}

async function createContactSheet({ projectId, sourcePath: requestedSourcePath, outputName }) {
  if (process.env.TRACK_AGENT_SCRIPT_PROJECT_ID && process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== projectId) {
    throw new Error("Le projectId de la demande ne correspond pas à la source d’analyse.");
  }
  const lockKey = projectId.replace(/[^a-zA-Z0-9._-]/gu, "_").slice(0, 100);
  await verifyResourceLease({ profile: "render", memoryMiB: 1024, cpuThreads: 1, locks: ["heavy-render", `project-write:${lockKey}`] });
  const projectDirectory = await resolveProject(projectId);
  let unresolvedSourcePath;
  if (requestedSourcePath) {
    const normalized = requestedSourcePath.replaceAll("\\", "/");
    if (path.isAbsolute(normalized) || normalized.split("/").includes("..")) throw new Error("Le média source doit être un chemin relatif contenu dans le projet.");
    unresolvedSourcePath = path.resolve(projectDirectory, normalized);
  } else {
    const rootFiles = (await readdir(projectDirectory, { withFileTypes: true }))
      .filter((entry) => entry.isFile() && path.extname(entry.name).toLowerCase() === ".mp4");
    if (rootFiles.length !== 1) throw new Error(`Une seule référence MP4 doit être présente à la racine; trouvé : ${rootFiles.length}.`);
    unresolvedSourcePath = path.join(projectDirectory, rootFiles[0].name);
  }
  if (path.extname(unresolvedSourcePath).toLowerCase() !== ".mp4") throw new Error("La source doit être un fichier MP4 du projet.");
  const sourcePath = await assertNoSymlinkPath(projectDirectory, unresolvedSourcePath, "file", "Vidéo source");
  const productionPath = await assertNoSymlinkPath(projectDirectory, path.join(projectDirectory, "production"), "directory", "Dossier production");
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,100}\.jpg$/iu.test(outputName)) throw new Error("Le nom de sortie doit être un nom de fichier JPEG simple.");
  const outputPath = path.join(productionPath, outputName);
  const temporaryPath = path.join(productionPath, `${outputName.slice(0, -4)}.pending.jpg`);
  const existingOutput = await lstat(outputPath).catch((error) => error?.code === "ENOENT" ? null : Promise.reject(error));
  if (existingOutput) throw new Error(`La planche existe déjà; aucun remplacement n’est permis : ${outputPath}`);

  const media = probeVideo(sourcePath);
  const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || "ffmpeg";
  const result = spawnSync(ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-i", sourcePath,
    "-vf", "fps=1/5,scale=480:-1,tile=4x3:padding=12:margin=12:color=white",
    "-frames:v", "1", "-q:v", "2", temporaryPath,
  ], { encoding: "utf8", windowsHide: true, timeout: 120_000, maxBuffer: 20_000_000 });
  if (result.error || result.status !== 0) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw new Error(`Échec de l’extraction FFmpeg : ${result.error?.message || result.stderr || `code ${result.status}`}`);
  }
  const outputStat = await lstat(temporaryPath).catch(() => null);
  if (!outputStat?.isFile() || outputStat.isSymbolicLink() || outputStat.size < 8_000) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw new Error("La planche de référence est absente ou incomplète.");
  }
  await rename(temporaryPath, outputPath);
  return { projectId, source: path.basename(sourcePath), outputPath, sizeBytes: outputStat.size, sampledAtSeconds: Array.from({ length: 12 }, (_, index) => index * 5).filter((time) => time < media.durationSeconds), durationSeconds: media.durationSeconds, width: media.width, height: media.height };
}

try {
  console.log(JSON.stringify(await createContactSheet(parseArgs(process.argv.slice(2))), null, 2));
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
