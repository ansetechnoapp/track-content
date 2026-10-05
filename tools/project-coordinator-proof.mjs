import { createHmac, randomBytes, timingSafeEqual } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const OPERATIONS = fileURLToPath(new URL("../work/project-dossier-operations/", import.meta.url));
async function key() {
  await mkdir(OPERATIONS, { recursive: true });
  const file = path.join(OPERATIONS, ".coordinator-key");
  try { return await readFile(file); } catch (error) { if (error.code !== "ENOENT") throw error; }
  try { await writeFile(file, randomBytes(32), { flag: "wx", mode: 0o600 }); }
  catch (error) { if (error.code !== "EEXIST") throw error; }
  return readFile(file);
}
function identity(project) {
  if (!project || project.archivedAt || project.capcutDrafts?.length !== 1 || project.capcutDrafts[0].label !== project.title) {
    throw new Error("Identité de création du coordinateur invalide.");
  }
  return { projectId: project.projectId, title: project.title, draftId: project.capcutDrafts[0].draftId };
}
async function operationFor(folderId, project) {
  if (!/^\d{8,}$/.test(folderId)) throw new Error("Identifiant de dossier du coordinateur invalide.");
  const operation = JSON.parse(await readFile(path.join(OPERATIONS, `${folderId}.json`), "utf8"));
  const expected = identity(project);
  if (operation.version !== 1 || operation.localId !== folderId || operation.stage !== "capcut-ready"
    || operation.projectId !== expected.projectId || operation.title !== expected.title || operation.draftId !== expected.draftId) {
    throw new Error("Le journal du coordinateur ne confirme pas cette création Studio/CapCut.");
  }
  return expected;
}
export async function issueCoordinatorProof(folderId, project) {
  const value = { schemaVersion: 1, folderId, ...await operationFor(folderId, project), expiresAt: Date.now() + 120_000 };
  return { value, signature: createHmac("sha256", await key()).update(JSON.stringify(value)).digest("hex") };
}
export async function verifyCoordinatorProof(proof, project) {
  if (!proof || proof.value?.schemaVersion !== 1 || typeof proof.signature !== "string" || !/^[a-f0-9]{64}$/.test(proof.signature)
    || !Number.isSafeInteger(proof.value.expiresAt) || proof.value.expiresAt < Date.now() || proof.value.expiresAt > Date.now() + 120_000) {
    throw new Error("Reçu de création absent, expiré ou invalide.");
  }
  const expected = await operationFor(proof.value.folderId, project);
  for (const field of Object.keys(expected)) if (proof.value[field] !== expected[field]) throw new Error("Identité différente du reçu de création.");
  const signature = createHmac("sha256", await key()).update(JSON.stringify(proof.value)).digest();
  if (!timingSafeEqual(signature, Buffer.from(proof.signature, "hex"))) throw new Error("Signature du coordinateur invalide.");
}
