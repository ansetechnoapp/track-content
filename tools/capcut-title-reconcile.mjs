#!/usr/bin/env node
import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";
import { ensureProjectServices } from "./project-services.mjs";
import { localAppUrl } from "./local-service-urls.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const WORKTREE_RUNTIME = initializeWorktreeRuntime();
const ROOT = WORKTREE_RUNTIME.primaryRoot;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
async function atomic(file, bytes) {
  const temporary = `${file}.${randomUUID()}.pending`;
  await writeFile(temporary, bytes, { flag: "wx" });
  await rename(temporary, file);
}
function closed() {
  const state = capcutRunning();
  if (state.detectable === false || state.open) throw new Error("CapCut doit être fermé et sa fermeture vérifiable pour corriger son titre.");
}
async function timelines(directory, depth = 0) {
  if (depth > 3) return [];
  const result = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isFile() && ["draft_content.json", "draft_info.json", "template-2.tmp"].includes(entry.name)) {
      const data = JSON.parse(await readFile(file, "utf8"));
      if (Array.isArray(data.tracks) && data.materials) result.push(file);
    } else if (entry.isDirectory()) result.push(...await timelines(file, depth + 1));
  }
  return result;
}
async function reconcile({ folderId, expectedTitle, title, apply }) {
  if (!/^\d{8,}$/.test(folderId) || !title || title !== title.trim() || title.length > 120 || !expectedTitle) throw new Error("Paramètres de correction du titre invalides.");
  const info = await readFile(path.join(ROOT, "project", folderId, "Info.md"), "utf8");
  const value = prefix => info.split(/\r?\n/).find(line => line.startsWith(prefix))?.match(/:\s*`([^`]+)`\s*$/)?.[1];
  const projectId = value("- Identifiant Studio");
  const draftId = value("- Identifiant CapCut");
  if (value("- Titre exact du projet") !== title || !projectId || !draftId) throw new Error("La correction doit garder l’identité et le titre canonique déjà confirmés.");
  const response = await fetch(localAppUrl("/api/content-production/projects?includeArchived=true"), { signal: AbortSignal.timeout(20000) });
  if (!response.ok) throw new Error("Studio/D1 non vérifié.");
  const studio = (await response.json()).projects.filter(project => project.projectId === projectId);
  if (studio.length !== 1 || studio[0].title !== title || studio[0].capcutDrafts?.length !== 1 || studio[0].capcutDrafts[0].draftId !== draftId) throw new Error("Studio/D1 ne confirme pas cette identité exacte.");
  const roots = defaultCapcutRoots();
  const matches = (await discoverCapcutProjects(roots)).filter(project => project.draftId === draftId);
  if (matches.length !== 1 || ![expectedTitle, title].includes(matches[0].name)) throw new Error("Le draftId ou son titre a changé; correction refusée.");
  closed();
  const project = matches[0];
  const files = [...new Set([path.join(project.projectPath, "draft_meta_info.json"),
    path.join(path.dirname(project.projectPath), "root_meta_info.json"), ...await timelines(project.projectPath)])];
  const changes = [];
  for (const file of files) {
    const before = await readFile(file);
    const data = JSON.parse(before.toString("utf8"));
    if (path.basename(file) === "root_meta_info.json") {
      const entries = data.all_draft_store?.filter(row => row.draft_id === draftId) || [];
      if (entries.length !== 1 || ![expectedTitle, title].includes(entries[0].draft_name)) throw new Error("L’index CapCut ne confirme pas un seul brouillon sous le titre attendu.");
      entries[0].draft_name = title;
    } else if (path.basename(file) === "draft_meta_info.json") {
      if (data.draft_id !== draftId || ![expectedTitle, title].includes(data.draft_name)) throw new Error("Les métadonnées CapCut ont changé.");
      data.draft_name = title;
    } else {
      if (![expectedTitle, title].includes(data.name)) throw new Error("Un miroir de timeline a un titre inattendu.");
      data.name = title;
    }
    if (JSON.stringify(data) !== JSON.stringify(JSON.parse(before.toString("utf8")))) changes.push({ file, before, after: Buffer.from(JSON.stringify(data)) });
  }
  if (!apply || !changes.length) return { status: apply ? "already-aligned" : "preview", folderId, projectId, draftId, title, expectedTitle, files: changes.map(item => item.file) };
  const backup = path.join(ROOT, "work", "capcut-title-reconcile", draftId, randomUUID());
  await mkdir(backup, { recursive: true });
  const written = [];
  await writeFile(path.join(backup, "manifest.json"), JSON.stringify({ projectId, draftId, title, files: changes.map((item, index) => ({ file: item.file, backup: `${index}.json`, sha256: hash(item.before) })) }, null, 2));
  for (const [index, item] of changes.entries()) await writeFile(path.join(backup, `${index}.json`), item.before, { flag: "wx" });
  try {
    for (const item of changes) {
      closed();
      if (hash(await readFile(item.file)) !== hash(item.before)) throw new Error("Un fichier CapCut a changé depuis l’aperçu.");
      await atomic(item.file, item.after);
      written.push(item);
    }
    const verified = (await discoverCapcutProjects(roots)).filter(item => item.draftId === draftId);
    if (verified.length !== 1 || verified[0].name !== title) throw new Error("La relecture de l’inventaire ne confirme pas le titre corrigé.");
    for (const item of written) if (hash(await readFile(item.file)) !== hash(item.after)) throw new Error("La correction d’un miroir n’est pas confirmée.");
    return { status: "aligned", folderId, projectId, draftId, title, backup, filesUpdated: written.length };
  } catch (error) {
    closed();
    for (const item of written.reverse()) {
      if (hash(await readFile(item.file)) !== hash(item.after)) throw new Error(`${error.message} Restauration suspendue : fichier modifié par un tiers; sauvegarde ${backup}.`);
      await atomic(item.file, item.before);
    }
    throw error;
  }
}
const args = process.argv.slice(2);
const option = flag => args[args.indexOf(flag) + 1];
if (args.includes("--apply") && !WORKTREE_RUNTIME.isPrimary) {
  throw new Error("La correction d’identité projet/CapCut doit être lancée depuis le worktree principal.");
}
await ensureProjectServices();
await withResourceLease({ profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write", "project-registry-write"] }, async () => {
  const result = await reconcile({ folderId: option("--folder"), expectedTitle: option("--expected-title"), title: option("--title"), apply: args.includes("--apply") });
  console.log(JSON.stringify(result, null, 2));
}).catch(error => { console.error(error.message); process.exitCode = 1; });
