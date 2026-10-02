import path from "node:path";
import { createHash, randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { defaultCapcutRoots, discoverCapcutProjects, normalizePath } from "./capcut-project-service.mjs";
import { inspectCapcutProject, resolveCapcutCutPreview, summarizeCapcutControlAudit } from "./capcut-control-service.mjs";

const TRANSITION_ACTIONS = new Set(["apply", "remove-all", "restore"]);
const TOOL_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const TRANSITION_SCRIPT = path.join(TOOL_DIRECTORY, "capcut_transitions_all.py");
const RESTORE_SCRIPT = path.join(TOOL_DIRECTORY, "capcut_split.py");

function requiredText(value, label) {
  const text = String(value || "");
  if (!text.trim() || text !== text.trim()) throw new Error(`${label} doit être présent sans espaces périphériques.`);
  return text;
}

function verifyDesktopLink({ dataRoot, projectId, draftId, projectTitle }) {
  const databasePath = path.join(dataRoot, "track-content.db");
  let database;
  try {
    database = new DatabaseSync(databasePath, { readOnly: true });
    const row = database.prepare(`
      SELECT p.project_id, p.title, l.draft_id, l.studio_title, l.capcut_title
      FROM projects p JOIN capcut_links l ON l.project_id = p.project_id
      WHERE p.project_id = ? AND p.archived_at_ms IS NULL
    `).get(projectId);
    if (!row) throw new Error(`Le projet Desktop ${projectId} n’existe pas ou n’a pas de liaison CapCut active.`);
    if (row.draft_id !== draftId) throw new Error("Le draftId demandé ne correspond pas à la liaison CapCut persistante.");
    if (row.title !== projectTitle || row.studio_title !== projectTitle || row.capcut_title !== projectTitle) {
      throw new Error("L’audit exige les titres Studio/CapCut strictement identiques au projet actif.");
    }
    return { projectId: row.project_id, draftId: row.draft_id, projectTitle: row.title };
  } catch (error) {
    if (error instanceof Error && /projet Desktop|draftId demandé|titres Studio/.test(error.message)) throw error;
    throw new Error(`La liaison CapCut Desktop ne peut pas être vérifiée en lecture seule : ${error instanceof Error ? error.message : String(error)}`);
  } finally {
    database?.close();
  }
}

function resolveDesktopProject({ dataRoot, projectId, draftId, projectTitle, roots }) {
  const link = verifyDesktopLink({ dataRoot, projectId, draftId, projectTitle });
  return discoverCapcutProjects(roots).then((projects) => {
    const matches = projects.filter((project) => project.draftId === link.draftId);
    if (matches.length !== 1) {
      throw new Error(matches.length
        ? "Plusieurs brouillons CapCut portent le draftId lié; l’écriture refuse une sélection ambiguë."
        : "Le brouillon CapCut lié est introuvable dans les racines locales reconnues.");
    }
    const [project] = matches;
    if (project.name !== link.projectTitle) throw new Error("Le titre du brouillon CapCut ne correspond pas exactement au projet Desktop lié.");
    return { link, project };
  });
}

function pythonCommand(dataRoot) {
  const root = path.resolve(dataRoot);
  const runtimeDirectory = String(process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || "").trim();
  const packaged = runtimeDirectory ? path.join(runtimeDirectory, "python", "python.exe") : "";
  const localAppData = String(process.env.LOCALAPPDATA || "").trim();
  const expectedDataRoot = localAppData ? path.resolve(localAppData, "TrackContent", "Desktop") : "";
  if (expectedDataRoot && path.normalize(root).toLowerCase() !== path.normalize(expectedDataRoot).toLowerCase()) {
    throw new Error("Les données Desktop configurées ne correspondent pas au profil Windows courant.");
  }
  if (runtimeDirectory) {
    if (!existsSync(packaged)) throw new Error("Python embarqué absent du runtime Desktop; aucune opération CapCut n’a été lancée.");
    return { executable: packaged, prefix: [] };
  }
  for (const candidate of [process.env.CAPCUT_PYTHON, path.resolve(".venv-video-tools/Scripts/python.exe")].filter(Boolean)) {
    if (existsSync(candidate)) return { executable: candidate, prefix: [] };
  }
  for (const candidate of ["python", "py"]) {
    const prefix = candidate === "py" ? ["-3"] : [];
    const result = spawnSync(candidate, [...prefix, "--version"], { encoding: "utf8", windowsHide: true, timeout: 5_000 });
    if (!result.error && result.status === 0) return { executable: candidate, prefix };
  }
  throw new Error("Python embarqué ou compatible absent; aucune opération CapCut n’a été lancée.");
}

export function isAcceptedPythonResult(exitCode, payload, acceptedOperations = []) {
  return exitCode === 0
    && (payload?.ok === true || acceptedOperations.includes(String(payload?.operation || "")));
}

function runPython(executable, prefix, script, args, { acceptedOperations = [] } = {}) {
  if (!existsSync(script)) throw new Error(`L’adaptateur CapCut est absent : ${script}`);
  const result = spawnSync(executable, [...prefix, script, ...args, "--json"], {
    cwd: process.cwd(), encoding: "utf8", windowsHide: true, timeout: 30 * 60 * 1000, maxBuffer: 8 * 1024 * 1024,
  });
  if (result.error) throw new Error(`Impossible de lancer l’adaptateur CapCut : ${result.error.message}`);
  let payload = null;
  try { payload = JSON.parse(String(result.stdout || "").trim()); } catch { /* detailed error below */ }
  if (!isAcceptedPythonResult(result.status, payload, acceptedOperations)) {
    throw new Error(String(payload?.error || result.stderr || "L’adaptateur CapCut a échoué sans rapport structuré."));
  }
  return payload;
}

function verifyExpectedFingerprint(audit, expectedFingerprint) {
  if (!expectedFingerprint) return;
  const actual = Array.isArray(audit.timelineHashes) ? audit.timelineHashes.join(":") : "";
  const expected = String(expectedFingerprint);
  if (actual !== expected) throw new Error("Les miroirs CapCut ont changé depuis l’audit; relance l’audit avant d’écrire.");
}

function ensureWritableAudit(audit, action) {
  if (!audit.capcut.detectable) {
    const detail = String(audit.capcut.detectionError || "cause inconnue").trim();
    throw new Error(`La détection du processus CapCut est indisponible (${detail}); aucune écriture ne sera tentée.`);
  }
  if (audit.capcut.open) throw new Error("CapCut est ouvert; ferme-le avant toute écriture.");
  if (!audit.mirrorsInSync) throw new Error("Les miroirs de timeline ne sont pas synchronisés; aucune écriture ne sera tentée.");
  if (action === "apply" && (!audit.aligned || audit.videoTrackCount !== 2 || audit.cutCount < 1)) {
    throw new Error("L’application exige deux pistes vidéo alignées et au moins un raccord détecté.");
  }
  if (action === "remove-all" && audit.transitionRefCount < 1 && audit.transitionMaterialCount < 1) {
    throw new Error("Aucune transition à retirer n’a été détectée.");
  }
}

function verifyKnownBackup({ dataRoot, projectId, draftId, backup }) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  try {
    const rows = database.prepare("SELECT draft_id, outputs_json FROM operations WHERE project_id=? AND tool_id='capcut'").all(projectId);
    const known = rows.some((row) => {
      if (row.draft_id !== draftId) return false;
      try {
        const outputs = JSON.parse(row.outputs_json);
        return outputs?.backup === backup || outputs?.report?.backup === backup;
      } catch { return false; }
    });
    if (!known) throw new Error("La sauvegarde sélectionnée ne correspond à aucune opération CapCut enregistrée dans Desktop.");
  } finally { database.close(); }
}

export async function planNativeCapcutTransitions({
  dataRoot,
  projectId,
  draftId,
  projectTitle,
  action,
  transitionSlug = "",
  transitionSequence = [],
  backup = "",
  expectedFingerprint = "",
  roots = defaultCapcutRoots(),
}) {
  if (!new Set(["apply", "remove-all", "restore"]).has(action)) throw new Error("action doit être apply, remove-all ou restore.");
  if (!dataRoot) throw new Error("Le chemin de données Track Content Desktop est absent.");
  const { link, project } = await resolveDesktopProject({ dataRoot, projectId: requiredText(projectId, "projectId"),
    draftId: requiredText(draftId, "draftId"), projectTitle: requiredText(projectTitle, "projectTitle"), roots });
  const audit = await inspectCapcutProject(project.projectPath, project);
  if (audit.draftId !== link.draftId || audit.name !== link.projectTitle) throw new Error("Le brouillon a changé d’identité pendant l’audit.");
  verifyExpectedFingerprint(audit, expectedFingerprint);
  ensureWritableAudit(audit, action);
  if (action === "restore") {
    const safeBackup = requiredText(backup, "backup");
    verifyKnownBackup({ dataRoot, projectId: link.projectId, draftId: link.draftId, backup: safeBackup });
    return { schema_version: 1, format: "track-content-capcut-transition-plan-v1", action, projectId: link.projectId,
      draftId: link.draftId, projectTitle: link.projectTitle, backup: safeBackup, fingerprint: audit.timelineHashes.join(":"), audit: summarizeCapcutControlAudit(audit) };
  }
  if (action === "remove-all") {
    return { schema_version: 1, format: "track-content-capcut-transition-plan-v1", action, projectId: link.projectId,
      draftId: link.draftId, projectTitle: link.projectTitle, fingerprint: audit.timelineHashes.join(":"),
      audit: summarizeCapcutControlAudit(audit), plan: { transitionRefCount: audit.transitionRefCount,
        transitionMaterialCount: audit.transitionMaterialCount, videoTrackCount: audit.videoTrackCount, cutCount: audit.cutCount } };
  }
  const python = pythonCommand(dataRoot);
  const args = ["plan", project.projectPath];
  if (action === "apply") {
    const sequence = Array.isArray(transitionSequence) ? transitionSequence : [];
    if (sequence.length > 24 || sequence.some((slug) => typeof slug !== "string" || !slug.trim())) throw new Error("Le template doit contenir de 1 à 24 slugs de transition valides.");
    if (transitionSlug && sequence.length) throw new Error("Choisis une transition unique ou un template, pas les deux.");
    if (sequence.length) args.push("--transition-sequence", JSON.stringify(sequence));
    else if (transitionSlug) args.push("--transition", requiredText(transitionSlug, "transitionSlug"));
    else throw new Error("Choisis une transition ou un template avant le précontrôle.");
  }
  const plan = runPython(python.executable, python.prefix, TRANSITION_SCRIPT, args);
  return { schema_version: 1, format: "track-content-capcut-transition-plan-v1", action, projectId: link.projectId,
    draftId: link.draftId, projectTitle: link.projectTitle, fingerprint: audit.timelineHashes.join(":"),
    audit: summarizeCapcutControlAudit(audit), plan: plan.plan };
}

export async function runNativeCapcutTransitions({
  dataRoot,
  projectId,
  draftId,
  projectTitle,
  action,
  transitionSlug = "",
  transitionSequence = [],
  backup = "",
  expectedFingerprint = "",
  roots = defaultCapcutRoots(),
}) {
  if (!TRANSITION_ACTIONS.has(action)) throw new Error("action CapCut inconnue.");
  const planned = await planNativeCapcutTransitions({ dataRoot, projectId, draftId, projectTitle, action,
    transitionSlug, transitionSequence, backup, expectedFingerprint, roots });
  const { link, project } = await resolveDesktopProject({ dataRoot, projectId, draftId, projectTitle, roots });
  const before = await inspectCapcutProject(project.projectPath, project);
  verifyExpectedFingerprint(before, planned.fingerprint);
  const python = pythonCommand(dataRoot);
  let result;
  if (action === "restore") {
    result = runPython(python.executable, python.prefix, RESTORE_SCRIPT,
      ["restore", project.projectPath, "--backup", backup, "--apply", "--require-capcut-closed"],
      { acceptedOperations: ["restore"] });
    if (result.operation !== "restore" || normalizePath(result.backup) !== normalizePath(backup)
      || !result.timeline_fingerprint_restored
      || result.timeline_fingerprint_after !== result.timeline_fingerprint_restored) {
      throw new Error("L’adaptateur n’a pas confirmé la restauration exacte de la sauvegarde CapCut connue.");
    }
  } else {
    const args = [action, project.projectPath];
    if (action === "apply" && Array.isArray(transitionSequence) && transitionSequence.length) {
      args.push("--transition-sequence", JSON.stringify(transitionSequence));
    } else if (action === "apply") args.push("--transition", requiredText(transitionSlug, "transitionSlug"));
    result = runPython(python.executable, python.prefix, TRANSITION_SCRIPT, args);
  }
  const after = await inspectCapcutProject(project.projectPath, project);
  if (after.draftId !== link.draftId || after.name !== link.projectTitle || !after.mirrorsInSync) {
    throw new Error("L’écriture a fini, mais le brouillon a changé d’identité ou ses miroirs sont désynchronisés; conserve la sauvegarde pour restauration.");
  }
  const checkedAt = new Date().toISOString();
  const backupPath = String(result.backup || (action === "restore" ? backup : ""));
  const beforeSummary = summarizeCapcutControlAudit(before);
  const afterSummary = summarizeCapcutControlAudit(after);
  const report = {
    schema_version: 1, format: "track-content-capcut-transition-report-v1", action,
    projectId: link.projectId, projectTitle: link.projectTitle, draftId: link.draftId,
    before, after, beforeSummary, afterSummary, backup: backupPath, result, checkedAt,
  };
  const reportBytes = Buffer.from(`${JSON.stringify(report, null, 2)}\n`, "utf8");
  const reportDirectory = path.resolve(dataRoot, "artifacts", "capcut");
  await mkdir(reportDirectory, { recursive: true });
  const reportPath = path.join(reportDirectory, `capcut-transitions-${randomUUID()}.json`);
  await writeFile(reportPath, reportBytes, { flag: "wx" });
  const reportRef = {
    storageRef: reportPath,
    sha256: createHash("sha256").update(reportBytes).digest("hex"),
    sizeBytes: reportBytes.length,
  };
  const resultSummary = action === "remove-all"
    ? { removedTransitionReferenceCount: result.removed_transition_reference_count, removedTransitionMaterialCount: result.removed_transition_material_count }
    : action === "apply"
      ? { cutCount: result.plan?.cut_count, videoTrackCount: result.plan?.video_track_count, expectedTransitionReferences: result.plan?.transition_reference_count_expected }
      : { restoredFingerprint: result.timeline_fingerprint_restored || result.restored_fingerprint || result.restoredFingerprint || "" };
  return { schema_version: 1, format: "track-content-capcut-transition-result-v1", action,
    projectId: link.projectId, projectTitle: link.projectTitle, draftId: link.draftId,
    before: beforeSummary, after: afterSummary,
    backup: backupPath, resultSummary, report: reportRef, checkedAt };
}

export async function inspectNativeCapcutControlAudit({
  dataRoot,
  projectId: rawProjectId,
  draftId: rawDraftId,
  projectTitle: rawProjectTitle,
  roots = defaultCapcutRoots(),
}) {
  const projectId = requiredText(rawProjectId, "projectId");
  const draftId = requiredText(rawDraftId, "draftId");
  const projectTitle = requiredText(rawProjectTitle, "projectTitle");
  if (!dataRoot) throw new Error("Le chemin de données Track Content Desktop est absent.");
  const link = verifyDesktopLink({ dataRoot, projectId, draftId, projectTitle });
  const matches = (await discoverCapcutProjects(roots)).filter((project) => project.draftId === link.draftId);
  if (matches.length !== 1) {
    throw new Error(matches.length
      ? "Plusieurs brouillons CapCut portent le draftId lié; l’audit refuse une sélection ambiguë."
      : "Le brouillon CapCut lié est introuvable dans les racines locales reconnues.");
  }
  const [project] = matches;
  if (project.name !== link.projectTitle) throw new Error("Le titre du brouillon CapCut ne correspond pas exactement au projet Desktop lié.");

  const audit = await inspectCapcutProject(project.projectPath, project);
  if (audit.draftId !== link.draftId || audit.name !== link.projectTitle) {
    throw new Error("Le brouillon a changé d’identité pendant l’inspection; le rapport est refusé.");
  }
  return {
    schema_version: 1,
    format: "track-content-capcut-control-audit-v1",
    projectId: link.projectId,
    projectTitle: link.projectTitle,
    draftId: link.draftId,
    checkedAt: new Date().toISOString(),
    summary: summarizeCapcutControlAudit(audit),
    audit,
  };
}

function previewFfmpegCommand(dataRoot) {
  const runtime = process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || path.join(path.dirname(dataRoot), "runtime");
  const bundled = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_PATH || path.join(runtime, "ffmpeg.exe");
  if (existsSync(bundled)) return bundled;
  return process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg";
}

async function renderCutPreviewImage(ffmpeg, preview, directory, cut, side) {
  const result = spawnSync(ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-ss", preview.timestamp.toFixed(3), "-i", preview.filePath,
    "-frames:v", "1", "-vf", "scale=360:-2", "-q:v", "3", "-f", "image2pipe", "-vcodec", "mjpeg", "pipe:1",
  ], { encoding: null, windowsHide: true, timeout: 30_000, maxBuffer: 12 * 1024 * 1024 });
  if (result.error) throw new Error(`FFmpeg ne peut pas créer l’aperçu ${side} du raccord ${cut} : ${result.error.message}`);
  if (result.status !== 0) throw new Error(`FFmpeg a refusé l’aperçu ${side} du raccord ${cut} : ${Buffer.from(result.stderr || []).toString("utf8").slice(0, 1200)}`);
  const bytes = Buffer.from(result.stdout || []);
  if (bytes.length < 4 || bytes.length > 10 * 1024 * 1024 || bytes[0] !== 0xff || bytes[1] !== 0xd8 || bytes.at(-2) !== 0xff || bytes.at(-1) !== 0xd9) {
    throw new Error(`FFmpeg n’a pas produit un JPEG valide pour le côté ${side} du raccord ${cut}.`);
  }
  const storageRef = path.join(directory, `cut-${String(cut).padStart(4, "0")}-${side}-${randomUUID()}.jpg`);
  await writeFile(storageRef, bytes, { flag: "wx" });
  return { storageRef, sha256: createHash("sha256").update(bytes).digest("hex"), sizeBytes: bytes.length,
    trackIndex: preview.trackIndex, timeSeconds: preview.timestamp };
}

export async function renderNativeCapcutCutPreviews({
  dataRoot, projectId: rawProjectId, draftId: rawDraftId, projectTitle: rawProjectTitle,
  cut: rawCut, trackIndex = null, roots = defaultCapcutRoots(),
}) {
  const projectId = requiredText(rawProjectId, "projectId");
  const draftId = requiredText(rawDraftId, "draftId");
  const projectTitle = requiredText(rawProjectTitle, "projectTitle");
  const cut = Number(rawCut);
  if (!dataRoot) throw new Error("Le chemin de données Track Content Desktop est absent.");
  if (!Number.isSafeInteger(cut) || cut < 1) throw new Error("Le numéro de raccord doit être un entier positif.");
  const link = verifyDesktopLink({ dataRoot, projectId, draftId, projectTitle });
  const matches = (await discoverCapcutProjects(roots)).filter((project) => project.draftId === link.draftId);
  if (matches.length !== 1) throw new Error(matches.length
    ? "Plusieurs brouillons CapCut portent le draftId lié; l’aperçu refuse une sélection ambiguë."
    : "Le brouillon CapCut lié est introuvable dans les racines locales reconnues.");
  const [project] = matches;
  if (project.name !== link.projectTitle) throw new Error("Le titre du brouillon CapCut ne correspond pas exactement au projet Desktop lié.");
  const audit = await inspectCapcutProject(project.projectPath, project);
  if (audit.draftId !== link.draftId || audit.name !== link.projectTitle || cut > audit.cutCount) {
    throw new Error("Le raccord ou l’identité du brouillon a changé depuis l’audit.");
  }
  const before = await resolveCapcutCutPreview(project.projectPath, cut, "before", trackIndex);
  const after = await resolveCapcutCutPreview(project.projectPath, cut, "after", before.trackIndex);
  const outputDirectory = path.join(path.resolve(dataRoot, "artifacts", "capcut", "previews"));
  await mkdir(outputDirectory, { recursive: true });
  let beforeResult;
  try {
    beforeResult = await renderCutPreviewImage(previewFfmpegCommand(dataRoot), before, outputDirectory, cut, "before");
    const afterResult = await renderCutPreviewImage(previewFfmpegCommand(dataRoot), after, outputDirectory, cut, "after");
    return { schema_version: 1, format: "track-content-capcut-cut-preview-v1", projectId: link.projectId,
      projectTitle: link.projectTitle, draftId: link.draftId, cut, atSeconds: audit.cuts[cut - 1]?.atSeconds || 0,
      before: beforeResult, after: afterResult, checkedAt: new Date().toISOString() };
  } catch (error) {
    if (beforeResult?.storageRef) await rm(beforeResult.storageRef, { force: true }).catch(() => undefined);
    throw error;
  }
}
