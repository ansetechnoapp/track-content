import { createHash, randomUUID } from "node:crypto";
import { cp, mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, normalizePath } from "./capcut-project-service.mjs";

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

function transactionsRoot(dataRoot) {
  return path.resolve(dataRoot, "backups", "capcut-append-transactions");
}

function assertCapcutProjectPath(projectPath) {
  const normalized = normalizePath(projectPath);
  const allowed = defaultCapcutRoots().some((root) => {
    const normalizedRoot = normalizePath(root);
    return normalized === normalizedRoot || normalized.startsWith(`${normalizedRoot}\\`);
  });
  if (!allowed) throw new Error("Le brouillon ne se trouve pas dans un dossier CapCut reconnu.");
}

function relativeWithin(root, candidate, message) {
  const relative = path.relative(root, candidate);
  if (!relative || path.isAbsolute(relative) || relative === ".." || relative.startsWith(`..${path.sep}`)) throw new Error(message);
  return relative;
}

function validateRelativePath(relative, message) {
  if (!relative || path.isAbsolute(relative) || relative === "." || relative === ".." || relative.startsWith(`..${path.sep}`)) throw new Error(message);
  return relative;
}

async function atomicJson(filePath, value) {
  await mkdir(path.dirname(filePath), { recursive: true });
  const temporary = `${filePath}.${randomUUID()}.pending`;
  await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
  try { await cp(temporary, filePath, { force: true }); }
  finally { await rm(temporary, { force: true }).catch(() => undefined); }
}

async function manifestPath(dataRoot, transactionId) {
  if (!/^[a-f0-9-]{32,36}$/iu.test(String(transactionId || ""))) throw new Error("Identifiant de transaction CapCut invalide.");
  return path.join(transactionsRoot(dataRoot), String(transactionId), "transaction.json");
}

export async function beginCapcutAppendTransaction({ dataRoot, projectPath, draftId, title, files, cleanupPaths = [] }) {
  assertCapcutProjectPath(projectPath);
  if (!String(draftId || "").trim() || !String(title || "").trim()) throw new Error("La transaction CapCut exige le draftId et le titre du brouillon lié.");
  const transactionId = randomUUID();
  const directory = path.join(transactionsRoot(dataRoot), transactionId);
  await mkdir(directory, { recursive: true });
  const entries = [];
  try {
    for (const [index, filePath] of [...new Set(files)].entries()) {
      const relativePath = relativeWithin(projectPath, filePath, "Un fichier de sauvegarde sort du dossier du brouillon CapCut.");
      const info = await stat(filePath);
      if (!info.isFile()) throw new Error("La sauvegarde transactionnelle accepte uniquement les fichiers CapCut.");
      const backupName = `${index}.bin`;
      const backupPath = path.join(directory, backupName);
      await cp(filePath, backupPath, { force: false, errorOnExist: true });
      entries.push({ relativePath, backupName, sha256: sha256(await readFile(backupPath)), sizeBytes: info.size });
    }
    const cleanupRelatives = cleanupPaths.map((candidate) => typeof candidate === "string"
      ? validateRelativePath(candidate, "Un chemin temporaire sort du brouillon CapCut.")
      : relativeWithin(projectPath, candidate, "Un chemin temporaire sort du brouillon CapCut."));
    const manifest = { schemaVersion: 1, transactionId, draftId, title, projectPath, status: "pending", files: entries, cleanupRelatives };
    await atomicJson(path.join(directory, "transaction.json"), manifest);
    return { transactionId, draftId, title };
  } catch (error) {
    await rm(directory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

async function readManifest(dataRoot, transactionId) {
  const filePath = await manifestPath(dataRoot, transactionId);
  const manifest = JSON.parse(await readFile(filePath, "utf8"));
  if (manifest.schemaVersion !== 1 || manifest.transactionId !== transactionId) throw new Error("La sauvegarde transactionnelle CapCut ne respecte pas le schéma v1.");
  assertCapcutProjectPath(manifest.projectPath);
  return { manifest, filePath, directory: path.dirname(filePath) };
}

export async function rollbackCapcutAppendTransaction(dataRoot, transaction) {
  const transactionId = typeof transaction === "string" ? transaction : transaction?.transactionId;
  const { manifest, directory } = await readManifest(dataRoot, transactionId);
  if (manifest.status === "committed") throw new Error("La transaction CapCut a déjà été validée et ne peut plus être restaurée automatiquement.");
  if (capcutRunning().open) throw new Error("Ferme CapCut avant de restaurer la sauvegarde transactionnelle.");
  const transactionRoot = transactionsRoot(dataRoot);
  if (path.dirname(directory) !== transactionRoot) throw new Error("Le dossier de sauvegarde transactionnelle est invalide.");
  for (const entry of manifest.files || []) {
    const relativePath = validateRelativePath(String(entry.relativePath || ""), "Un chemin de restauration CapCut est invalide.");
    const backupName = validateRelativePath(String(entry.backupName || ""), "Un nom de sauvegarde CapCut est invalide.");
    const backupPath = path.resolve(directory, backupName);
    if (path.dirname(backupPath) !== path.resolve(directory)) throw new Error("Un fichier de sauvegarde CapCut sort du dossier de transaction.");
    const bytes = await readFile(backupPath);
    if (sha256(bytes) !== entry.sha256 || bytes.length !== entry.sizeBytes) throw new Error("L’empreinte d’un fichier de sauvegarde CapCut est invalide.");
    const destination = path.resolve(manifest.projectPath, relativePath);
    relativeWithin(manifest.projectPath, destination, "Un chemin de restauration CapCut sort du brouillon lié.");
    await mkdir(path.dirname(destination), { recursive: true });
    await writeFile(destination, bytes);
  }
  for (const relative of manifest.cleanupRelatives || []) {
    const destination = path.resolve(manifest.projectPath, validateRelativePath(String(relative), "Un chemin temporaire CapCut est invalide."));
    relativeWithin(manifest.projectPath, destination, "Un chemin temporaire CapCut sort du brouillon lié.");
    await rm(destination, { recursive: true, force: true });
  }
  await rm(directory, { recursive: true, force: true });
}

export async function commitCapcutAppendTransaction(dataRoot, transaction) {
  const transactionId = typeof transaction === "string" ? transaction : transaction?.transactionId;
  const { manifest, filePath, directory } = await readManifest(dataRoot, transactionId);
  if (manifest.status !== "pending") throw new Error("La transaction CapCut n’est plus en attente de validation.");
  await atomicJson(filePath, { ...manifest, status: "committed" });
  await rm(directory, { recursive: true, force: true }).catch(() => undefined);
}

export async function recoverCapcutAppendTransactions(dataRoot) {
  const root = transactionsRoot(dataRoot);
  let entries = [];
  try { entries = await readdir(root, { withFileTypes: true }); } catch (error) { if (error?.code === "ENOENT") return; throw error; }
  for (const entry of entries.filter((item) => item.isDirectory())) {
    const manifestPath = path.join(root, entry.name, "transaction.json");
    let manifest;
    try { manifest = JSON.parse(await readFile(manifestPath, "utf8")); }
    catch (error) {
      if (error?.code === "ENOENT") { await rm(path.join(root, entry.name), { recursive: true, force: true }); continue; }
      throw error;
    }
    if (manifest.status === "committed") await rm(path.join(root, entry.name), { recursive: true, force: true });
    else await rollbackCapcutAppendTransaction(dataRoot, manifest.transactionId);
  }
}
