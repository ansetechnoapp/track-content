import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, rm, stat, statfs, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

import { makeBlankProductionProject } from "../app/domain/content-production.ts";
import { capcutRunning } from "./capcut-control-service.mjs";
import { createEmptyCapcutProject } from "./capcut-comparison-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { runLocalCommand } from "./local-process.mjs";

const MIB = 1024 * 1024;
const CREATE_RESOURCES = { profile: "light", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write", "project-write", "project-dossier-index"] };

function requireDesktopApproval() {
  const approvalId = String(process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID || "").trim();
  if (!approvalId || process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID !== "desktop.project-dossier-create"
    || process.env.TRACK_AGENT_SCRIPT_ID !== "desktop.project-dossier-create"
    || !String(process.env.TRACK_AGENT_SCRIPT_PROJECT_ID || "").trim()
    || process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID !== process.env.TRACK_AGENT_SCRIPT_PROJECT_ID
    || !String(process.env.TRACK_AGENT_SCRIPT_RUN_ID || "").trim()) {
    throw new Error("Cette création exige la confirmation récente de l’action native dans Track Content Desktop.");
  }
  const lease = JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE || "null");
  const resources = lease?.resources;
  if (!lease?.id || Number(resources?.memoryMiB) < 512 || Number(resources?.cpuThreads) < 1
    || !Array.isArray(resources?.locks) || !resources.locks.includes("capcut-write")
    || !resources.locks.includes("project-dossier-index")
    || !resources.locks.some((lock) => lock === "project-write" || lock.startsWith("project-write:"))) {
    throw new Error("La création doit démarrer sous le bail partagé de 512 Mio, un thread CPU et les verrous projet/CapCut.");
  }
  return approvalId;
}

export function projectIdForTitle(title) {
  return `desktop-${createHash("sha256").update(title, "utf8").digest("hex").slice(0, 32)}`;
}

export function validateTitle(title) {
  if (typeof title !== "string" || !title.trim() || title !== title.trim() || [...title].length > 120 || /[\r\n\0]/.test(title)) {
    throw new Error("Le titre exact doit contenir de 1 à 120 caractères, sans espace au début ni à la fin et tenir sur une ligne.");
  }
}

function makeDesktopProject(title, projectId, capcut, relation, metadata = {}) {
  const project = makeBlankProductionProject(projectId, title);
  project.niche = metadata.niche || metadata.category || "";
  project.editorialLine = metadata.editorialLine || "";
  project.contentType = metadata.contentType || "";
  project.format = metadata.format || "";
  project.style = metadata.style || "";
  project.audience = metadata.audience || "";
  project.promise = metadata.promise || metadata.subject || "";
  project.publicationChannel = metadata.channel || "";
  project.capcutNote = "Le montage final sera réalisé dans ce projet CapCut lié.";
  project.storyboardNote = "Compléter le plan de production du dossier local Desktop après création.";
  project.animationNote = metadata.generator ? `Outil prévu : ${metadata.generator}` : "";
  project.capcutDrafts = [{ draftId: capcut.draftId, label: title, linkedAt: new Date().toISOString(), relation }];
  return project;
}

async function runDesktopCli(args, { timeoutMs = 120_000 } = {}) {
  const executable = String(process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE || "").trim();
  if (!executable) throw new Error("Track Content Desktop n’a pas transmis le chemin de son binaire natif.");
  const details = await stat(executable).catch(() => null);
  if (!details?.isFile()) throw new Error(`Le binaire Desktop est introuvable : ${executable}`);
  const result = await runLocalCommand(executable, args, { cwd: process.cwd(), timeoutMs, resources: CREATE_RESOURCES });
  if (result.code !== 0) throw new Error((result.stderr || result.stdout || `Le binaire Desktop a quitté avec le code ${result.code}.`).trim());
  try { return JSON.parse(result.stdout); }
  catch { throw new Error(`La commande Desktop n’a pas renvoyé le JSON attendu : ${result.stdout.slice(0, 1000)}`); }
}

async function readCapcutInventory(root) {
  const projects = await discoverCapcutProjects([root]);
  if (!projects.length) throw new Error(`Aucun brouillon CapCut lisible dans ${root}. Un modèle 1080×1920 à deux pistes vidéo est nécessaire.`);
  return projects;
}

async function templateCopyBytes(directory) {
  let total = 0;
  const entries = await (await import("node:fs/promises")).readdir(directory, { withFileTypes: true });
  for (const entry of entries) {
    if (entry.name.toLowerCase() === ".locked") continue;
    const candidate = path.join(directory, entry.name);
    if (entry.isSymbolicLink()) throw new Error(`Le modèle CapCut contient un lien symbolique non pris en charge : ${candidate}`);
    if (entry.isDirectory()) total += await templateCopyBytes(candidate);
    else if (entry.isFile()) total += (await stat(candidate)).size;
  }
  return total;
}

async function checkTemplateAndDestination(projects, root) {
  const candidates = [];
  for (const project of projects) {
    if (project.schemaVersion !== 360000 || project.appSource !== "cc" || project.operatingSystem.toLowerCase() !== "windows") continue;
    const data = await readFile(project.draftPath, "utf8").then((value) => JSON.parse(value)).catch(() => null);
    if (!data || data.canvas_config?.width !== 1080 || data.canvas_config?.height !== 1920) continue;
    const tracks = Array.isArray(data.tracks) ? data.tracks.filter((track) => track?.type === "video") : [];
    if (tracks.length !== 2 || tracks.some((track) => !Array.isArray(track.segments) || !track.segments.length)) continue;
    candidates.push(project);
  }
  if (!candidates.length) throw new Error("Aucun modèle CapCut vertical Windows avec deux pistes vidéo remplies n’est disponible. Aucun brouillon n’a été créé.");
  const bytes = await templateCopyBytes(candidates[0].projectPath);
  const disk = await statfs(root).catch(() => null);
  if (!disk) throw new Error("L’espace libre du dossier CapCut ne peut pas être vérifié.");
  const freeBytes = Number(disk.bavail) * Number(disk.bsize);
  const requiredBytes = Math.ceil(bytes * 1.2) + 64 * MIB;
  if (freeBytes < requiredBytes) throw new Error(`Espace CapCut insuffisant : ${Math.floor(freeBytes / MIB)} Mio libres, ${Math.ceil(requiredBytes / MIB)} Mio estimés nécessaires.`);
  return { template: candidates[0], copyBytes: bytes, freeBytes };
}

function existingCapcutForResume(inventory, draftId, title) {
  const matches = inventory.filter((project) => project.draftId === draftId);
  if (matches.length !== 1 || matches[0].name !== title) {
    throw new Error("Le draftId sauvegardé pour la reprise n’est pas présent une seule fois sous le titre exact dans l’inventaire CapCut.");
  }
  return matches[0];
}

async function createOrReuseCapcut(title, projectId, preview) {
  const roots = defaultCapcutRoots();
  const root = roots[0];
  if (!root) throw new Error("LOCALAPPDATA ne fournit aucun dossier CapCut géré sur cet ordinateur.");
  const inventory = await readCapcutInventory(root);
  const exact = inventory.filter((project) => project.name === title);
  if (exact.length > 1) throw new Error(`Plusieurs brouillons CapCut portent exactement « ${title} »; la création est bloquée.`);
  if (exact.length === 1) {
    const draft = exact[0];
    await runDesktopCli(["dossiers", "project-preview", title, projectId, draft.draftId]);
    return { draft, relation: "linked", created: false, inventoryCount: inventory.length };
  }
  const status = capcutRunning();
  if (status.open) throw new Error("CapCut est ouvert. Ferme-le avant de créer un brouillon vide.");
  const template = await checkTemplateAndDestination(inventory, root);
  const localAppData = String(process.env.LOCALAPPDATA || "").trim();
  if (!localAppData) throw new Error("LOCALAPPDATA est absent; le dossier de sauvegarde CapCut ne peut pas être préparé.");
  const appDataDisk = await statfs(localAppData).catch(() => null);
  if (!appDataDisk || Number(appDataDisk.bavail) * Number(appDataDisk.bsize) < 64 * MIB) {
    throw new Error("Le disque de stockage Desktop/CapCut doit disposer d’au moins 64 Mio libres pour les métadonnées et la reprise.");
  }
  const backupRoot = path.join(localAppData, "TrackContent", "Desktop", "backups", "capcut-create");
  await mkdir(backupRoot, { recursive: true });
  const created = await createEmptyCapcutProject({ title, requestId: `desktop-project-${projectId}`, launch: false, capcutRoot: root, backupRoot });
  if (!created?.draftId || created.name !== title) throw new Error("CapCut n’a pas confirmé le draftId et le titre exact; conserve le run pour reprise.");
  await runDesktopCli(["dossiers", "project-preview", title, projectId, created.draftId]);
  return { draft: { ...created, name: created.name }, relation: "created", created: true,
    templatePath: template.template.projectPath, templateBytes: template.copyBytes, freeBytes: template.freeBytes, inventoryCount: inventory.length };
}

async function persistProjectAndDossier(title, projectId, capcut, relation, approvalId, metadata) {
  const temporary = path.join(os.tmpdir(), `track-content-project-create-${randomUUID()}.json`);
  const project = makeDesktopProject(title, projectId, capcut, relation, metadata);
  const request = {
    schema_version: 1,
    project_id: projectId,
    title,
    draft_id: capcut.draftId,
    capcut_title: capcut.name,
    capcut_path: capcut.projectPath,
    approval_id: approvalId,
    project,
  };
  await writeFile(temporary, `${JSON.stringify(request)}\n`, { encoding: "utf8", flag: "wx" });
  try { return await runDesktopCli(["dossiers", "project-create", temporary]); }
  finally { await rm(temporary, { force: true }); }
}

export async function createNativeProjectDossier({ title, metadata = {} }) {
  validateTitle(title);
  for (const [key, raw] of Object.entries(metadata || {})) {
    const value = String(raw || "").trim();
    if (/[\r\n\0]/.test(value) || [...value].length > 500) throw new Error(`La valeur ${key} doit tenir sur une ligne et faire au plus 500 caractères.`);
    if (value) metadata[key] = value;
  }
  const approvalId = requireDesktopApproval();
  const projectId = projectIdForTitle(title);
  const preview = await runDesktopCli(["dossiers", "project-preview", title, projectId]);
  if (preview.format !== "track-content-project-create-preview-v1" || preview.ready !== true) {
    throw new Error("Le précontrôle natif n’a pas confirmé la création.");
  }
  if (preview.mode === "already-complete") {
    console.log(JSON.stringify({ schema_version: 1, status: "already-complete", project: preview.project, folder_id: preview.folder_id }, null, 2));
    return;
  }
  const { draft, relation } = preview.mode === "resume-dossier"
    ? { draft: existingCapcutForResume(await readCapcutInventory(defaultCapcutRoots()[0]), preview.project.draft_id, title), relation: "resumed" }
    : await createOrReuseCapcut(title, projectId, preview);
  if (draft.name !== title) throw new Error("Le titre CapCut ne correspond pas exactement au projet demandé.");
  const result = await persistProjectAndDossier(title, projectId, draft, relation, approvalId, metadata);
  console.log(JSON.stringify({ ...result, capcut_relation: relation, capcut_created_in_this_run: preview.mode !== "resume-dossier" && relation === "created" }, null, 2));
}
