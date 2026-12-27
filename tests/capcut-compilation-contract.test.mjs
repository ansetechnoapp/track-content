import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../", import.meta.url);
const read = (file) => readFile(new URL(file, root), "utf8");

test("l’écran Compilation rapide et son traitement ne sont plus présents", async () => {
  const [domainCatalog, nativeCatalog, server, packageJson, artifactService] = await Promise.all([
    read("backend/domain/tool-catalog.ts"),
    read("backend/desktop/src/tool_catalog.rs"),
    read("tools/speech-removal-server.mjs"),
    read("package.json"),
    read("tools/tool-artifact-service.mjs"),
  ]);
  for (const source of [domainCatalog, nativeCatalog]) {
    assert.doesNotMatch(source, /capcut-compilation-builder|CompilationTemplate|CompilationJob|compilationTemplates|case "compilation"|\/tools\?tool=compilation/);
  }
  assert.doesNotMatch(server, /capcut\/compilation|createCompilationJob|getCompilationJob|hydrateCompilationJobs/);
  assert.doesNotMatch(packageJson, /capcut:compilation/);
  assert.doesNotMatch(artifactService, /"compilation"/);
  assert.doesNotMatch(nativeCatalog, /capcut\.compilation|"compilation"\s*,/);
});
