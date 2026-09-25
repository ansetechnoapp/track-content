#!/usr/bin/env node

import { mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { probeVideo } from "./video-media-probe.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(ROOT, "project");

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
  if (!/^\d{8,}$/.test(localProjectId)) throw new Error("Utilisation : pnpm run video:capcut-manifest -- --project <identifiant-dossier> [--media-dir production/capcut-media] [--track-name <nom>]");
  const projectDirectory = path.join(PROJECTS_ROOT, localProjectId);
  const infoPath = path.join(projectDirectory, "Info.md");
  const identity = identityFromInfo(await readFile(infoPath, "utf8").catch(() => ""));
  if (identity.localProjectId !== localProjectId || !identity.title || identity.title !== identity.capcutTitle || !identity.projectId || !identity.draftId) {
    throw new Error("Info.md doit contenir le titre exact, les identifiants Studio/CapCut et un titre CapCut identique.");
  }

  const mediaDirectory = path.resolve(projectDirectory, argValue(args, "--media-dir", "production/capcut-media"));
  if (!inside(projectDirectory, mediaDirectory) || !(await stat(mediaDirectory).catch(() => null))?.isDirectory()) {
    throw new Error("Le dossier source doit exister à l’intérieur du dossier de production sélectionné.");
  }
  const files = (await readdir(mediaDirectory, { withFileTypes: true }))
    .filter((entry) => entry.isFile() && path.extname(entry.name).toLowerCase() === ".mp4")
    .map((entry) => path.join(mediaDirectory, entry.name))
    .sort((left, right) => path.basename(left).localeCompare(path.basename(right), "fr", { numeric: true }));
  if (!files.length) throw new Error("Aucun MP4 n’a été trouvé dans le dossier source.");
  if (files.length > 100) throw new Error("Le dossier contient plus de 100 MP4; préparer plusieurs pistes distinctes.");

  const media = files.map((filePath, index) => {
    const details = probeVideo(filePath);
    if (details.width !== 1080 || details.height !== 1920 || details.fps !== 30) {
      throw new Error(`${path.basename(filePath)} doit être vertical 1080×1920 à 30 i/s; détecté ${details.width}×${details.height} à ${details.fps} i/s.`);
    }
    return {
      scene: index + 1,
      title: path.basename(filePath, path.extname(filePath)),
      durationSeconds: Number(details.durationSeconds.toFixed(3)),
      sourceDurationSeconds: Number(details.durationSeconds.toFixed(3)),
      file: path.relative(projectDirectory, filePath).replaceAll("\\", "/"),
      fileName: path.basename(filePath),
      width: details.width,
      height: details.height,
      fps: details.fps,
      hasAudio: details.hasAudio,
    };
  });
  const durationSeconds = Number(media.reduce((sum, clip) => sum + clip.durationSeconds, 0).toFixed(3));
  const productionDirectory = path.join(projectDirectory, "production");
  const manifestPath = path.join(productionDirectory, "capcut-manifest.json");
  const replace = args.includes("--replace");
  const dryRun = args.includes("--dry-run");
  if (!replace && !dryRun && await stat(manifestPath).catch(() => null)) {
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
    trackName,
    format: "9:16",
    width: 1080,
    height: 1920,
    fps: 30,
    durationSeconds,
    renderer: "Médias locaux préparés par scripts; montage final dans CapCut",
    clips: media,
    generatedAt: new Date().toISOString(),
  };
  if (!dryRun) {
    await mkdir(productionDirectory, { recursive: true });
    await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  }
  return { dryRun, written: !dryRun, manifestPath, trackName, clipCount: media.length, durationSeconds, projectId: identity.projectId, draftId: identity.draftId, clips: media.map(({ file, durationSeconds: duration }) => ({ file, durationSeconds: duration })) };
}

try {
  const result = await createManifest(process.argv.slice(2));
  console.log(JSON.stringify(result, null, 2));
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
