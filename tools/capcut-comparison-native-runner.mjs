import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, realpath, rename, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { DatabaseSync } from "node:sqlite";

import { appendComparisonToCurrent } from "./capcut-comparison-service.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";
import { commitCapcutAppendTransaction, rollbackCapcutAppendTransaction } from "./capcut-append-transaction-service.mjs";
import { getResourceSchedulerStatus } from "./resource-scheduler.mjs";
import { desktopDataRoot, verifyNativeProjectLink } from "./capcut-frame-animation-native-runner.mjs";

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const MAX_MANIFEST_BYTES = 8 * 1024 * 1024;
const REQUIRED_WRITE_RESOURCES = { memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] };

export function parseArgs(argv) {
  const allowed = new Set(["action", "project-id", "draft-id", "project-title", "request-path", "track-title"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement les options déclarées pour comparison-append.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!new Set(["preflight", "insert"]).has(values.action)) throw new Error("action doit être preflight ou insert.");
  for (const key of ["project-id", "draft-id", "project-title", "request-path"]) {
    if (!String(values[key] || "").trim()) throw new Error(`${key} est obligatoire.`);
  }
  if (values["project-id"].length > 150 || values["draft-id"].length > 200 || values["project-title"].length > 160) {
    throw new Error("Le contexte du projet dépasse une limite autorisée.");
  }
  values["track-title"] ||= "COMPARAISON";
  if (!values["track-title"].trim() || values["track-title"] !== values["track-title"].trim() || values["track-title"].length > 100) {
    throw new Error("track-title doit contenir de 1 à 100 caractères sans espaces ajoutés aux extrémités.");
  }
  return values;
}

async function readSavedManifest(dataRoot, projectId, projectTitle, requestPath) {
  const projectKey = sha256(Buffer.from(projectId, "utf8")).slice(0, 24);
  const expectedRoot = await realpath(path.join(dataRoot, "artifacts", "comparison", projectKey));
  const candidate = await realpath(path.resolve(requestPath));
  const relative = path.relative(expectedRoot, candidate);
  if (!relative || path.isAbsolute(relative) || relative === ".." || relative.startsWith(`..${path.sep}`) || path.basename(candidate).toLowerCase() !== "manifest.json") {
    throw new Error("request-path doit désigner un manifeste Comparaison enregistré dans les artefacts du projectId actif.");
  }
  const info = await stat(candidate);
  if (!info.isFile() || info.size <= 0 || info.size > MAX_MANIFEST_BYTES) throw new Error("Le manifeste Comparaison est vide ou dépasse 8 Mio.");
  const bytes = await readFile(candidate);
  const manifest = JSON.parse(bytes.toString("utf8"));
  if (manifest?.format !== "track-content-comparison-plan" || manifest?.schemaVersion !== 1) throw new Error("Le manifeste doit respecter le schéma track-content-comparison-plan v1.");
  if (manifest.projectId !== projectId || manifest.projectTitle !== projectTitle) throw new Error("Le projectId ou le titre du manifeste ne correspond pas exactement au projet Desktop actif.");
  if (manifest.preflight?.ready !== true || !manifest.comparison || typeof manifest.comparison !== "object") throw new Error("Le manifeste doit contenir un plan Comparaison valide et déjà précontrôlé.");
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT a.tool_id, a.name, a.mime_type, a.sha256, a.metadata_json, p.current_revision
      FROM artifacts a JOIN projects p ON p.project_id=a.project_id
      WHERE a.project_id=? AND a.storage_ref=?
    `).get(projectId, candidate);
    if (!row || row.tool_id !== "comparison" || row.name !== "manifest.json" || row.mime_type !== "application/json") {
      throw new Error("Le manifeste n’est pas un artefact Comparaison inscrit dans SQLite pour ce projet.");
    }
    if (sha256(bytes) !== row.sha256) throw new Error("Le SHA-256 du manifeste diffère de son reçu SQLite.");
    let metadata;
    try { metadata = JSON.parse(row.metadata_json); } catch { throw new Error("Les métadonnées SQLite du manifeste sont illisibles."); }
    if (!Number.isInteger(metadata.expectedRevision) || metadata.expectedRevision !== row.current_revision) {
      throw new Error("Le manifeste Comparaison ne correspond plus à la révision courante du projet; réexporte le plan.");
    }
  } finally { database.close(); }
  return { candidate, manifest, sha256: sha256(bytes), sizeBytes: bytes.length };
}

async function writeArtifact(dataRoot, projectId, value, name) {
  const projectKey = sha256(Buffer.from(projectId, "utf8")).slice(0, 24);
  const directory = path.join(dataRoot, "artifacts", "comparison", projectKey, "capcut-append");
  await mkdir(directory, { recursive: true });
  const destination = path.join(directory, `comparison-append-${randomUUID()}.json`);
  const bytes = Buffer.from(`${JSON.stringify(value, null, 2)}\n`, "utf8");
  const temporary = `${destination}.${randomUUID()}.pending`;
  await writeFile(temporary, bytes, { flag: "wx" });
  await rename(temporary, destination);
  const root = await realpath(dataRoot);
  const resolved = await realpath(destination);
  const relative = path.relative(root, resolved);
  if (!relative || path.isAbsolute(relative) || relative.startsWith(`..${path.sep}`)) throw new Error("L’artefact Comparaison sort du stockage Desktop autorisé.");
  return { kind: "report", name, mimeType: "application/json", storageRef: resolved, sha256: sha256(bytes), sizeBytes: bytes.length };
}

async function resourcePreflight(env, getSchedulerStatus = getResourceSchedulerStatus) {
  let inherited = null;
  try { inherited = JSON.parse(env.TRACK_CONTENT_RESOURCE_LEASE || "null"); } catch { /* bail invalide: réadmission via le scheduler */ }
  if (inherited?.id && inherited?.resources) {
    const locks = new Set(inherited.resources.locks || []);
    const missing = REQUIRED_WRITE_RESOURCES.locks.some((lock) => !locks.has(lock));
    if (inherited.resources.memoryMiB < REQUIRED_WRITE_RESOURCES.memoryMiB || inherited.resources.cpuThreads < REQUIRED_WRITE_RESOURCES.cpuThreads || missing) {
      return { ready: false, reason: "Le bail partagé est inférieur aux ressources ou au verrou capcut-write requis.", required: REQUIRED_WRITE_RESOURCES };
    }
    return { ready: true, inheritedLeaseId: inherited.id, required: REQUIRED_WRITE_RESOURCES };
  }
  const scheduler = await getSchedulerStatus();
  const reservedMemory = scheduler.active.reduce((sum, item) => sum + Number(item.resources?.memoryMiB || 0), 0);
  const reservedCpu = scheduler.active.reduce((sum, item) => sum + Number(item.resources?.cpuThreads || 0), 0);
  const heldLocks = new Set(scheduler.active.flatMap((item) => item.resources?.locks || []));
  const reasons = [];
  if (reservedMemory + REQUIRED_WRITE_RESOURCES.memoryMiB > scheduler.limits.totalMemoryMiB - scheduler.limits.minimumFreeMemoryMiB
    || scheduler.availableMemoryMiB < scheduler.limits.minimumFreeMemoryMiB + REQUIRED_WRITE_RESOURCES.memoryMiB) reasons.push("La réserve RAM système empêche l’insertion.");
  if (reservedCpu + REQUIRED_WRITE_RESOURCES.cpuThreads > scheduler.limits.cpuThreads) reasons.push("Le plafond CPU partagé empêche l’insertion.");
  if (REQUIRED_WRITE_RESOURCES.locks.some((lock) => heldLocks.has(lock))) reasons.push("Un autre traitement détient déjà le verrou capcut-write.");
  return { ready: reasons.length === 0, reasons, scheduler, required: REQUIRED_WRITE_RESOURCES };
}

export async function runComparisonAppend(argv = process.argv.slice(2), env = process.env, dependencies = {}) {
  const args = parseArgs(argv);
  const dataRoot = desktopDataRoot(env);
  const context = verifyNativeProjectLink({
    dataRoot,
    projectId: args["project-id"],
    draftId: args["draft-id"],
    projectTitle: args["project-title"],
    ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
  });
  const saved = await readSavedManifest(dataRoot, context.projectId, context.title, args["request-path"]);
  const capcutStatus = dependencies.capcutStatus || capcutRunning;
  const capcut = capcutStatus();
  const resources = await resourcePreflight(env, dependencies.getResourceSchedulerStatus);
  const blockers = [];
  if (capcut.detectable === false) blockers.push(`Impossible de confirmer que CapCut est fermé : ${capcut.detectionError || "détection du processus indisponible"}.`);
  if (capcut.open) blockers.push("Ferme CapCut avant l’ajout au brouillon lié.");
  if (!resources.ready) blockers.push(...(resources.reasons || [resources.reason]));
  const resultBase = {
    format: "track-content-comparison-capcut-preflight",
    schemaVersion: 1,
    status: blockers.length ? "blocked" : "ready",
    action: args.action,
    projectId: context.projectId,
    draftId: context.draftId,
    projectTitle: context.title,
    manifestPath: saved.candidate,
    manifestSha256: saved.sha256,
    sourceA: { fileName: saved.manifest.comparison.sourceA?.fileName || "", path: saved.manifest.comparison.sourceA?.localPath || "" },
    sourceB: { fileName: saved.manifest.comparison.sourceB?.fileName || "", path: saved.manifest.comparison.sourceB?.localPath || "" },
    policy: "Réutilise uniquement les médias vidéo déjà présents dans le brouillon CapCut lié; aucune piste existante ni aucun média vidéo ne sera remplacé.",
    resources,
    blockers,
  };
  if (args.action === "preflight") {
    if (!blockers.length) {
      try {
        resultBase.append = await appendComparisonToCurrent({
          comparison: saved.manifest.comparison,
          draftId: context.draftId,
          projectTitle: context.title,
          dataRoot,
          trackTitle: args["track-title"],
          preflightOnly: true,
          capcutStatus,
          appendAuthorization: () => verifyNativeProjectLink({ dataRoot, projectId: context.projectId, draftId: context.draftId, projectTitle: context.title }),
        });
      } catch (error) {
        blockers.push(error instanceof Error ? error.message : String(error));
        resultBase.status = "blocked";
        resultBase.blockers = blockers;
      }
    }
    resultBase.artifacts = [await writeArtifact(dataRoot, context.projectId, resultBase, `Précontrôle CapCut · ${context.title}`)];
    return resultBase;
  }
  if (blockers.length) throw new Error(`Précontrôle bloqué : ${blockers.join("; ")}`);

  let append = null;
  try {
    append = await appendComparisonToCurrent({
      comparison: saved.manifest.comparison,
      draftId: context.draftId,
      projectTitle: context.title,
      dataRoot,
      trackTitle: args["track-title"],
      capcutStatus,
      appendAuthorization: () => verifyNativeProjectLink({ dataRoot, projectId: context.projectId, draftId: context.draftId, projectTitle: context.title }),
    });
    const audit = append.audit || {};
    if (append.safeAppend !== true || append.target?.draftId !== context.draftId || append.target?.name !== context.title
      || audit.sameDraft !== true || audit.exactTitle !== true || audit.existingTracksPreserved !== true
      || audit.existingVideoMaterialsPreserved !== true || audit.mirrorsInSync !== true || audit.importedMediaCount !== 0) {
      throw new Error("L’ajout CapCut n’a pas passé les contrôles d’identité, de préservation des pistes et des miroirs.");
    }
    const receipt = {
      format: "track-content-comparison-capcut-insert",
      schemaVersion: 1,
      status: "completed",
      projectId: context.projectId,
      draftId: context.draftId,
      projectTitle: context.title,
      manifestPath: saved.candidate,
      manifestSha256: saved.sha256,
      result: { ...append, transaction: undefined },
    };
    receipt.artifacts = [await writeArtifact(dataRoot, context.projectId, receipt, `Pistes Comparaison · ${context.title}`)];
    await commitCapcutAppendTransaction(dataRoot, append.transaction);
    return receipt;
  } catch (error) {
    if (append?.transaction) await rollbackCapcutAppendTransaction(dataRoot, append.transaction).catch((restoreError) => {
      error.message += ` La restauration reste requise : ${restoreError.message}`;
    });
    throw error;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runComparisonAppend().then((result) => process.stdout.write(`${JSON.stringify(result)}\n`)).catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
