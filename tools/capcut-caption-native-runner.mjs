import { createHash, randomUUID } from "node:crypto";
import { copyFile, lstat, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  applyCapcutCaptionConversion,
  preflightCapcutCaptionConversion,
} from "./capcut-caption-conversion-service.mjs";

const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const MAX_DEPTH = 4;
let stopRequested = false;

export function parseArgs(argv) {
  const parsed = {};
  for (let index = 0; index < argv.length; index += 1) {
    const option = argv[index];
    if (!["--action", "--draft-id"].includes(option) || parsed[option]) {
      throw new Error(`Option inconnue ou répétée : ${option || "(vide)"}`);
    }
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) throw new Error(`Valeur absente pour ${option}.`);
    parsed[option] = value;
    index += 1;
  }
  if (!new Set(["preflight", "apply"]).has(parsed["--action"])) {
    throw new Error("--action doit être preflight ou apply.");
  }
  const draftId = String(parsed["--draft-id"] || "").trim();
  if (!/^[A-Za-z0-9._-]{1,120}$/.test(draftId)) {
    throw new Error("--draft-id doit être l’identifiant exact d’un brouillon CapCut (1 à 120 caractères sûrs).");
  }
  return { action: parsed["--action"], draftId };
}

function dataDirectory(override) {
  const configured = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  const localAppData = process.env.LOCALAPPDATA;
  const root = override || configured || (localAppData ? path.join(localAppData, "TrackContent", "Desktop") : "");
  if (!root || !path.isAbsolute(root)) throw new Error("Le dossier de données Desktop absolu est indisponible.");
  return path.resolve(root);
}

async function timelineFiles(projectPath) {
  const files = [];
  async function visit(directory, depth = 0) {
    if (depth > MAX_DEPTH) return;
    const entries = await readdir(directory, { withFileTypes: true });
    for (const entry of entries) {
      const candidate = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        await visit(candidate, depth + 1);
      } else if (TIMELINE_NAMES.has(entry.name)) {
        const metadata = await lstat(candidate);
        if (metadata.isSymbolicLink() || !metadata.isFile()) {
          throw new Error(`Un miroir de timeline n’est pas un fichier local ordinaire : ${candidate}`);
        }
        try {
          JSON.parse(await readFile(candidate, "utf8"));
          files.push(candidate);
        } catch (error) {
          if (error instanceof SyntaxError) continue;
          throw error;
        }
      }
    }
  }
  await visit(projectPath);
  return files.sort((left, right) => left.localeCompare(right));
}

async function fingerprint(files) {
  const digest = createHash("sha256");
  const entries = [];
  for (const filePath of files) {
    const bytes = await readFile(filePath);
    digest.update(path.basename(filePath));
    digest.update(bytes);
    entries.push({ filePath, bytes, sha256: createHash("sha256").update(bytes).digest("hex") });
  }
  return { sha256: digest.digest("hex"), entries };
}

export async function createVerifiedBackup(preflight, draftId, operationId, { dataDir, revalidate } = {}) {
  if (!/^[A-Za-z0-9._-]{1,120}$/.test(String(draftId || ""))) throw new Error("Identifiant draftId invalide pour la sauvegarde.");
  if (!/^caption-conversion-[0-9a-f-]{36}$/i.test(String(operationId || ""))) throw new Error("Identifiant d’opération invalide pour la sauvegarde.");
  const root = dataDirectory(dataDir);
  const projectPath = path.resolve(preflight.projectPath);
  const projectMetadata = await lstat(projectPath);
  if (projectMetadata.isSymbolicLink() || !projectMetadata.isDirectory()) throw new Error("Le dossier du brouillon CapCut n’est pas un dossier local ordinaire.");
  const files = await timelineFiles(projectPath);
  const source = await fingerprint(files);
  if (!files.length || source.sha256 !== preflight.sourceFingerprint) {
    throw new Error("Les miroirs de timeline ne correspondent plus au précontrôle; aucune sauvegarde ni écriture n’a été lancée.");
  }

  const backupParent = path.join(root, "backups", "capcut", draftId);
  await mkdir(backupParent, { recursive: true });
  const backupDirectory = path.join(backupParent, operationId);
  await mkdir(backupDirectory, { recursive: false });
  try {
    const filesManifest = [];
    for (const entry of source.entries) {
      const relativePath = path.relative(projectPath, entry.filePath);
      if (!relativePath || relativePath.startsWith("..") || path.isAbsolute(relativePath)) {
        throw new Error("Un miroir de timeline sort du dossier du brouillon CapCut.");
      }
      const destination = path.join(backupDirectory, relativePath);
      await mkdir(path.dirname(destination), { recursive: true });
      await copyFile(entry.filePath, destination, 1);
      const copied = await readFile(destination);
      if (createHash("sha256").update(copied).digest("hex") !== entry.sha256) {
        throw new Error(`La copie de sauvegarde ne correspond pas au miroir ${path.basename(entry.filePath)}.`);
      }
      filesManifest.push({ relativePath, sha256: entry.sha256, bytes: entry.bytes.length });
    }
    const manifest = {
      schema_version: 1,
      format: "track-content-desktop-capcut-backup",
      operationId,
      draftId,
      projectName: preflight.name,
      createdAt: new Date().toISOString(),
      sourceFingerprint: source.sha256,
      files: filesManifest,
    };
    const manifestPath = path.join(backupDirectory, "backup-manifest.json");
    await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, { flag: "wx" });
    const refreshed = await (revalidate || (() => preflightCapcutCaptionConversion(draftId)))();
    if (refreshed.sourceFingerprint !== source.sha256 || refreshed.capcut.open) {
      throw new Error("Le brouillon CapCut a changé ou CapCut s’est ouvert après la sauvegarde; l’écriture est annulée.");
    }
    return { backupDirectory, manifestPath, manifest, latestPreflight: refreshed };
  } catch (error) {
    // Keep a verified backup if it is complete; remove only a partial folder.
    const manifestPath = path.join(backupDirectory, "backup-manifest.json");
    try { await lstat(manifestPath); }
    catch { await rm(backupDirectory, { recursive: true, force: true }).catch(() => undefined); }
    throw error;
  }
}

export async function runCaptionConversion({ action, draftId }) {
  if (!new Set(["preflight", "apply"]).has(action)) throw new Error("Action de conversion non prise en charge.");
  if (!/^[A-Za-z0-9._-]{1,120}$/.test(String(draftId || ""))) throw new Error("Identifiant draftId invalide.");
  const preflight = await preflightCapcutCaptionConversion(draftId);
  if (action === "preflight") {
    return {
      schema_version: 1,
      format: "track-content-desktop-capcut-caption-preflight",
      result: preflight,
      alreadyConverted: Boolean(preflight.existingTrackId && !preflight.needsSimpleTextRepair),
    };
  }
  if (stopRequested) throw new Error("L’exécution a été annulée avant la sauvegarde.");
  if (preflight.capcut.open) throw new Error("CapCut est ouvert. Ferme-le avant la conversion.");
  const alreadyConverted = Boolean(preflight.existingTrackId && !preflight.needsSimpleTextRepair);
  if (alreadyConverted) {
    return {
      schema_version: 1,
      format: "track-content-desktop-capcut-caption-conversion",
      status: "already_applied",
      operationId: null,
      draftId,
      target: { draftId, name: preflight.name },
      conversion: { idempotent: true, audit: { ok: true, mirrorsInSync: true, existingTracksPreserved: true } },
      backup: null,
      cancelDeferred: stopRequested,
    };
  }
  if (!preflight.captionSegmentCount) throw new Error("Aucune légende Pro exploitable n’a été trouvée.");
  const operationId = `caption-conversion-${randomUUID()}`;
  const backup = await createVerifiedBackup(preflight, draftId, operationId);
  if (stopRequested) throw new Error(`L’exécution a été annulée avant l’écriture. La sauvegarde vérifiée est conservée : ${backup.backupDirectory}`);
  const result = await applyCapcutCaptionConversion({ draftId, operationId });
  const output = {
    schema_version: 1,
    format: "track-content-desktop-capcut-caption-conversion",
    status: "completed",
    ...result,
    backup: { directory: backup.backupDirectory, manifestPath: backup.manifestPath, files: backup.manifest.files },
    cancelDeferred: stopRequested,
  };
  const reportPath = path.join(backup.backupDirectory, "conversion-result.json");
  await writeFile(reportPath, `${JSON.stringify(output, null, 2)}\n`, { flag: "wx" });
  return { ...output, reportPath };
}

async function main() {
  process.once("SIGTERM", () => { stopRequested = true; });
  process.once("SIGINT", () => { stopRequested = true; });
  try {
    const args = parseArgs(process.argv.slice(2));
    const output = await runCaptionConversion(args);
    process.stdout.write(`${JSON.stringify(output)}\n`);
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}
