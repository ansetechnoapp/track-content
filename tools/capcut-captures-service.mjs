import { lstat, realpath } from "node:fs/promises";
import path from "node:path";
import { capcutSourceEncodingChecked } from "./capcut-media-source.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";

const MAX_CAPTURE_SOURCE_BYTES = 250 * 1024 * 1024;
const VIDEO_EXTENSIONS = new Set([".avi", ".m4v", ".mkv", ".mov", ".mp4", ".mpeg", ".mpg", ".webm"]);

export async function listCapcutCaptureSources(draftId, expectedTitle) {
  const requestedDraftId = String(draftId || "").trim();
  const title = String(expectedTitle || "");
  if (!requestedDraftId || !title) throw new Error("L’inspection des captures exige le draftId lié et le titre exact du projet.");

  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const matchingProjects = projects.filter((item) => item.draftId === requestedDraftId);
  if (matchingProjects.length !== 1) {
    throw new Error(matchingProjects.length ? "Plusieurs brouillons CapCut portent le draftId lié; la sélection est ambiguë." : "Le brouillon CapCut lié est introuvable.");
  }
  const [project] = matchingProjects;
  if (project.name !== title) throw new Error("Le titre du brouillon CapCut ne correspond pas exactement au projet Studio lié.");

  const media = [];
  for (const item of project.materials) {
    if (!VIDEO_EXTENSIONS.has(path.extname(item.path || "").toLowerCase())) continue;
    const entry = {
      mediaId: item.mediaId,
      name: item.name || item.fileName,
      fileName: item.fileName,
      duration: item.duration,
      width: item.width,
      height: item.height,
      occurrenceCount: item.occurrenceCount,
      trackIndexes: item.trackIndexes,
      sourcePath: "",
      sourceEncoding: "unavailable",
      sizeBytes: null,
      available: false,
      blocker: "Le fichier source du média CapCut est introuvable.",
    };
    if (!item.mediaId || !item.path) { media.push(entry); continue; }
    try {
      const metadata = await lstat(item.path);
      if (metadata.isSymbolicLink() || !metadata.isFile()) {
        entry.blocker = "La source CapCut n’est pas un fichier ordinaire.";
        media.push(entry);
        continue;
      }
      if (metadata.size <= 0) {
        entry.blocker = "Le fichier source CapCut est vide.";
        media.push(entry);
        continue;
      }
      entry.sizeBytes = metadata.size;
      if (metadata.size > MAX_CAPTURE_SOURCE_BYTES) {
        entry.blocker = "La vidéo dépasse la limite de 250 Mio.";
        media.push(entry);
        continue;
      }
      entry.sourcePath = await realpath(item.path);
      entry.sourceEncoding = await capcutSourceEncodingChecked(entry.sourcePath);
      if (entry.sourceEncoding === "capcut-online-material") {
        entry.blocker = "Le stock CapCut est indisponible ou son encodage n’a pas pu être vérifié.";
        media.push(entry);
        continue;
      }
      entry.available = true;
      entry.blocker = null;
    } catch {
      entry.blocker = "Le fichier source CapCut est inaccessible.";
    }
    media.push(entry);
  }

  return {
    schema_version: 1,
    format: "track-content-capcut-capture-sources",
    draftId: project.draftId,
    name: project.name,
    media,
    checkedAt: new Date().toISOString(),
  };
}
