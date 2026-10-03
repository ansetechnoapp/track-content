import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const componentPath = new URL("../app/components/video-comparison-builder.tsx", import.meta.url);
const thunksPath = new URL("../app/store/workspace-thunks.ts", import.meta.url);

test("l’autosauvegarde Comparison applique un patch au projet le plus récent", async () => {
  const [component, thunks] = await Promise.all([
    readFile(componentPath, "utf8"),
    readFile(thunksPath, "utf8"),
  ]);

  assert.match(thunks, /const current = productionWorkspace\.get\(\)\.projects\.find\(\(project\) => project\.projectId === payload\.projectId\)/);
  assert.match(thunks, /const updated = \{ \.\.\.current, \.\.\.payload\.patch, projectId: current\.projectId \}/);
  assert.match(thunks, /const linkError = activeCapCutLinkRequirementError\(updated\);[\s\S]*?productionWorkspace\.setProjects\(\(projects\) => projects\.map/);
  assert.doesNotMatch(component, /upsertProject/);
  assert.match(component, /persistProjectDocument\(\{ comparison: saved, updatedAt: saved\.updatedAt \}\)/);
  assert.match(component, /if \(draftEditVersion\.current === saveVersion\) setDraftDirty\(false\)/);
  assert.match(component, /const latestDraft = draftRef\.current \|\| hydratedDraft/);
  assert.match(component, /latestSource\.fileName === initialSource\.fileName[\s\S]*?!hasRealLocalPath\(latestSource\.localPath\)/);
  assert.match(component, /\}, latestDraft\)/, "la récupération des fichiers fusionne avec le brouillon le plus récent");
});

test("Comparison distingue l’échec local des états D1 et IndexedDB", async () => {
  const component = await readFile(componentPath, "utf8");

  assert.match(component, /function workspaceLocalFailureNotice\(cause: unknown, subject: string\): string \{\s*return `\$\{subject\} non enregistré localement/);
  assert.match(component, /workspace\.cacheError && \(workspace\.phase === "offline" \|\| workspace\.phase === "conflict"\)[\s\S]*?D1 n’a pas confirmé la sauvegarde et IndexedDB n’a pas confirmé de copie locale/);
  assert.match(component, /: workspace\.cacheError\s*\? "Copie locale indisponible · vérifie la sauvegarde"/);
});

test("les actions de récupération Reuse rendent les échecs de copie et téléchargement visibles", async () => {
  const reuse = await readFile(new URL("../app/components/capcut-reuse-studio.tsx", import.meta.url), "utf8");

  assert.match(reuse, /setRecoveryError\("La copie de l’identifiant a échoué/);
  assert.match(reuse, /setRecoveryError\("La copie du rapport JSON a échoué/);
  assert.match(reuse, /if \(blobUrl\) URL\.revokeObjectURL\(blobUrl\);[\s\S]*?setRecoveryError\("Le téléchargement du rapport JSON a échoué/);
  assert.match(reuse, /recoveryError,[\s\S]*?role="alert"/);
});
