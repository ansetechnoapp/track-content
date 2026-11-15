#!/usr/bin/env node

import { lstat, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { probeVideo } from "./video-media-probe.mjs";
import { assertNoSymlinkPath } from "./project-path-guards.mjs";
import { verifyResourceLease } from "./resource-scheduler.mjs";
import { ensureProjectMediaTree, getMediaRoot } from "./media-path-resolver.mjs";
import { resolvePrimaryWorktreeRoot } from "./worktree-runtime.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(resolvePrimaryWorktreeRoot(ROOT), "project");

function argValue(args, name, fallback = "") {
  const index = args.indexOf(name);
  return index >= 0 ? String(args[index + 1] || "").trim() : fallback;
}

function inside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

function identityFromInfo(text) {
  const match = (pattern) => text.match(pattern)?.[1]?.trim() || "";
  return {
    localProjectId: match(/^- Identifiant local du dossier\s*:\s*`([^`]+)`/m),
    title: match(/^- Titre exact du projet\s*:\s*`([^`]+)`/m),
    capcutTitle: match(/^- Titre CapCut vérifié\s*:\s*`([^`]+)`/m),
    projectId: match(/^- Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/m),
    draftId: match(/^- Identifiant CapCut \(`draftId`\)\s*:\s*`([^`]+)`/m),
  };
}

async function createManifest(args) {
  const localProjectId = argValue(args, "--project");
  const studioProjectId = argValue(args, "--studio-project-id");
  if (!/^\d{8,}$/.test(localProjectId) || !studioProjectId) throw new Error("Utilisation : pnpm run agent:scripts -- approve-run video.capcut-manifest --project-id <projectId> --input projectId=<projectId> --input localProjectId=<dossier> --input mediaDirectory=04_rendus/master_1080p --input format=<9:16|16:9> --input trackName=<nom>");
  const projectLockKey = studioProjectId.replace(/[^a-zA-Z0-9._-]/gu, "_").slice(0, 100);
  await verifyResourceLease({ profile: "write", memoryMiB: 512, cpuThreads: 1, locks: [`project-write:${projectLockKey}`] });
  const format = argValue(args, "--format", "9:16");
  const canvas = format === "9:16"
    ? { width: 1080, height: 1920 }
    : format === "16:9"
      ? { width: 1920, height: 1080 }
      : null;
  if (!canvas) throw new Error("Le format doit être 9:16 ou 16:9.");
  const projectDirectory = path.join(PROJECTS_ROOT, localProjectId);
  const realProjectDirectory = await assertNoSymlinkPath(PROJECTS_ROOT, projectDirectory, "directory", "Dossier-projet");
  if (process.env.TRACK_AGENT_SCRIPT_PROJECT_ID && process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== studioProjectId) {
    throw new Error("Le projectId de la demande approuvée ne correspond pas à l’identité Studio du manifeste.");
  }
  const infoPath = path.join(projectDirectory, "Info.md");
  await assertNoSymlinkPath(realProjectDirectory, infoPath, "file", "Info.md");
  const identity = identityFromInfo(await readFile(infoPath, "utf8").catch(() => ""));
  if (identity.localProjectId !== localProjectId || identity.projectId !== studioProjectId || !identity.title || identity.title !== identity.capcutTitle || !identity.draftId) {
    throw new Error("Info.md doit contenir le titre exact, les identifiants Studio/CapCut et un titre CapCut identique.");
  }

  const dryRun = args.includes("--dry-run");
  if (!dryRun) await ensureProjectMediaTree(localProjectId);
  const mediaRoot = getMediaRoot();
  const projectMediaRoot = path.resolve(mediaRoot, localProjectId);
  const mediaInput = argValue(args, "--media-dir", "04_rendus/master_1080p");
  const mediaDirectory = path.isAbsolute(mediaInput) ? path.resolve(mediaInput) : path.resolve(projectMediaRoot, mediaInput);
  if (!inside(projectMediaRoot, mediaDirectory)) throw new Error("Le dossier MP4 doit rester sous medias/<folderId>.");
  const realMediaDirectory = await assertNoSymlinkPath(projectMediaRoot, mediaDirectory, "directory", "Dossier média du hub");
  const files = (await readdir(mediaDirectory, { withFileTypes: true }))
    .filter((entry) => entry.isFile() && path.extname(entry.name).toLowerCase() === ".mp4")
    .map((entry) => path.join(realMediaDirectory, entry.name))
    .sort((left, right) => path.basename(left).localeCompare(path.basename(right), "fr", { numeric: true }));
  if (!files.length) throw new Error("Aucun MP4 n’a été trouvé dans le dossier source.");
  if (files.length > 100) throw new Error("Le dossier contient plus de 100 MP4; préparer plusieurs pistes distinctes.");

  const media = files.map((filePath, index) => {
    const details = probeVideo(filePath);
    if (details.width !== canvas.width || details.height !== canvas.height || details.fps !== 30) {
      throw new Error(`${path.basename(filePath)} doit être ${format} (${canvas.width}×${canvas.height}) à 30 i/s; détecté ${details.width}×${details.height} à ${details.fps} i/s.`);
    }
    return {
      scene: index + 1,
      title: path.basename(filePath, path.extname(filePath)),
      durationSeconds: Number(details.durationSeconds.toFixed(3)),
      sourceDurationSeconds: Number(details.durationSeconds.toFixed(3)),
      file: path.relative(mediaRoot, filePath).replaceAll("\\", "/"),
      fileName: path.basename(filePath),
      width: details.width,
      height: details.height,
      fps: details.fps,
      hasAudio: details.hasAudio,
    };
  });
  const durationSeconds = Number(media.reduce((sum, clip) => sum + clip.durationSeconds, 0).toFixed(3));
  const productionDirectory = path.join(projectDirectory, "production");
  const realProductionDirectory = await assertNoSymlinkPath(realProjectDirectory, productionDirectory, "directory", "Dossier production");
  const manifestPath = path.join(productionDirectory, "capcut-manifest.json");
  const realManifestPath = path.join(realProductionDirectory, path.basename(manifestPath));
  const replace = args.includes("--replace");
  if (!replace && !dryRun && await lstat(realManifestPath).catch(() => null)) {
    throw new Error(`Le manifeste existe déjà : ${manifestPath}. Relance avec --replace après avoir vérifié que tu veux le régénérer.`);
  }
  const trackName = argValue(args, "--track-name", `Track Content · ${identity.title} · Montage`);
  if (!trackName.trim() || trackName.length > 120) throw new Error("Le nom de la piste doit contenir de 1 à 120 caractères.");
  const manifest = {
    schema: 1,
    localProjectId,
    projectId: identity.projectId,
    draftId: identity.draftId,
    title: identity.title,
    mediaStorage: "media-hub",
    trackName,
    format,
    width: canvas.width,
    height: canvas.height,
    fps: 30,
    durationSeconds,
    renderer: "Rendu local Canvas 2D + WebCodecs H.264; piste assemblée dans CapCut",
    clips: media,
    generatedAt: new Date().toISOString(),
  };
  if (!dryRun) {
    await mkdir(realProductionDirectory, { recursive: true });
    await writeFile(realManifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  }
  return { dryRun, written: !dryRun, manifestPath: realManifestPath, trackName, format, width: canvas.width, height: canvas.height, clipCount: media.length, durationSeconds, projectId: identity.projectId, draftId: identity.draftId, clips: media.map(({ file, durationSeconds: duration }) => ({ file, durationSeconds: duration })) };
}

try {
  const result = await createManifest(process.argv.slice(2));
  console.log(JSON.stringify(result, null, 2));
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
