import { mkdir, readFile, realpath, rename, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { createHash, randomUUID } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { desktopDataRoot } from "./desktop-data-root.mjs";
import { inspectCapcutDraft } from "./capcut-draft-inspection.mjs";

// Both surfaces expose the same report shape, media paths included: the Rust
// classifier (media.rs) and the web one (content-media.ts) read path, kind and
// occurrences directly. The artifact is the durable copy under Desktop data.
const RECEIPT_ARTIFACT_DIRECTORY = "media";
const RECEIPT_FORMAT = "track-content-capcut-draft-inspection";
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

export function parseArgs(argv) {
  const allowed = new Set(["project-id", "draft-id", "project-title"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement --project-id, --draft-id et --project-title.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  for (const key of ["project-id", "draft-id", "project-title"]) {
    if (!String(values[key] || "").trim()) throw new Error(`${key} est obligatoire.`);
  }
  if (values["project-id"].length > 150 || values["draft-id"].length > 200 || values["project-title"].length > 120) {
    throw new Error("Le contexte du projet dépasse une limite autorisée.");
  }
  return values;
}

/** Read-only control that the requested draft is the project's unique CapCut link. */
export function verifyNativeProjectLink({ dataRoot, projectId, draftId, projectTitle, ownerProjectId = "" }) {
  if (ownerProjectId && ownerProjectId !== projectId) throw new Error("projectId reçu du registre et projectId de la demande ne correspondent pas.");
  const databasePath = path.join(dataRoot, "track-content.db");
  const database = new DatabaseSync(databasePath, { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT p.project_id, p.title, l.draft_id, l.studio_title, l.capcut_title
      FROM projects p
      JOIN capcut_links l ON l.project_id = p.project_id
      WHERE p.project_id = ? AND p.archived_at_ms IS NULL
    `).get(projectId);
    if (!row) throw new Error(`Le projet natif ${projectId} n’existe pas, est archivé ou ne possède pas de liaison CapCut.`);
    if (row.draft_id !== draftId) throw new Error("draftId refusé : il ne correspond pas à la liaison unique du projet actif.");
    if (row.title !== projectTitle || row.studio_title !== projectTitle || row.capcut_title !== projectTitle) {
      throw new Error("L’inspection exige le titre Studio et le titre CapCut strictement identiques au contexte natif.");
    }
    return { projectId: row.project_id, draftId: row.draft_id, title: row.title };
  } finally {
    database.close();
  }
}

function publicMedia(media) {
  if (!media.occurrences) return { ...media };
  const { occurrences, ...rest } = media;
  return { ...rest, occurrences: occurrences.map(({ trackIndex, segmentIndex, segmentId, materialId, targetStart, targetDuration, visible, horizontal }) => ({
    trackIndex, segmentIndex, segmentId, materialId, targetStart, targetDuration, visible, horizontal,
  })) };
}

/**
 * Classification reads one flat inventory: every video, image and audio
 * material of the draft, paths included. `report.media` is that catalog; the
 * nested `catalog` key stays for consumers that only want the video grouping.
 */
function publicReport(report, catalog) {
  return {
    draftId: report.draftId,
    name: report.name,
    duration: report.duration,
    fps: report.fps,
    width: report.width,
    height: report.height,
    sourceFingerprint: report.sourceFingerprint,
    checkedAt: report.checkedAt,
    media: catalog.map(publicMedia),
    catalog: catalog.map(publicMedia),
  };
}

async function writeReceipt(dataRoot, projectId, value) {
  const projectFolder = String(projectId).replace(/[^a-zA-Z0-9._-]/gu, "_");
  const directory = path.join(dataRoot, "artifacts", RECEIPT_ARTIFACT_DIRECTORY, projectFolder);
  await mkdir(directory, { recursive: true });
  const destination = path.join(directory, `capcut-draft-inspection-${randomUUID()}.json`);
  const temporary = `${destination}.${randomUUID()}.pending`;
  await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
  await rename(temporary, destination);
  const root = await realpath(dataRoot);
  const resolved = await realpath(destination);
  const relative = path.relative(root, resolved);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) throw new Error("Le rapport ne se trouve pas sous les données Desktop autorisées.");
  const info = await stat(resolved);
  if (!info.isFile() || info.size <= 0) throw new Error("Le rapport d’inspection est vide ou inaccessible.");
  const bytes = await readFile(resolved);
  return {
    kind: "report",
    name: `Inspection · ${value.report.name}`,
    mimeType: "application/json",
    storageRef: resolved,
    sha256: sha256(bytes),
    sizeBytes: bytes.length,
    metadata: { phase: "inspect", draftId: value.report.draftId, sourceFingerprint: value.report.sourceFingerprint },
  };
}

export async function runCapcutDraftInspection(argv, env = process.env) {
  const args = parseArgs(argv);
  const dataRoot = desktopDataRoot(env);
  const context = verifyNativeProjectLink({
    dataRoot,
    projectId: args["project-id"],
    draftId: args["draft-id"],
    projectTitle: args["project-title"],
    ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
  });
  return buildInspection({ dataRoot, context });
}

/** One read of the linked draft feeds both the stdout receipt and the Desktop artifact. */
export async function buildInspection({ dataRoot, context }) {
  const report = await inspectCapcutDraft(context.draftId);
  if (report.draftId !== context.draftId || report.name !== context.title) {
    throw new Error("Le projet CapCut n’a pas le draftId et le titre exacts de la liaison Desktop.");
  }
  const publicValue = publicReport(report, report.catalog);
  const result = {
    format: RECEIPT_FORMAT,
    schemaVersion: 1,
    toolId: "media",
    projectId: context.projectId,
    draftId: context.draftId,
    projectTitle: context.title,
    report: publicValue,
  };
  return { ...result, artifacts: [await writeReceipt(dataRoot, context.projectId, { ...result, report: publicValue })] };
}

export async function runCli(argv = process.argv.slice(2), env = process.env) {
  const result = await runCapcutDraftInspection(argv, env);
  process.stdout.write(`${JSON.stringify(result)}\n`);
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
