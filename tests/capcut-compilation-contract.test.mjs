import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../", import.meta.url);
const read = (file) => readFile(new URL(file, root), "utf8");

test("l’écran Compilation rapide et son traitement ne sont plus présents", async () => {
  const [configuration, modules, workspace, webCatalog, nativeCatalog, preferences, api, server, proxy, styles, packageJson, artifactService] = await Promise.all([
    read("app/components/studio-shell-configuration.tsx"),
    read("app/components/studio-shell-modules.tsx"),
    read("app/components/studio-tool-workspace.tsx"),
    read("backend/domain/tool-catalog.ts"),
    read("native/track-content-desktop/src/tool_catalog.rs"),
    read("app/store/preferences-slice.ts"),
    read("app/store/api.ts"),
    read("tools/speech-removal-server.mjs"),
    read("app/api/capcut/[...segments]/route.ts"),
    read("app/globals.css"),
    read("package.json"),
    read("tools/tool-artifact-service.mjs"),
  ]);

  for (const source of [configuration, modules, workspace, webCatalog, nativeCatalog, preferences, api]) {
    assert.doesNotMatch(source, /capcut-compilation-builder|CompilationTemplate|CompilationJob|compilationTemplates|case "compilation"|\/tools\?tool=compilation/);
  }
  assert.doesNotMatch(server, /capcut\/compilation|createCompilationJob|getCompilationJob|hydrateCompilationJobs/);
  assert.doesNotMatch(styles, /compilation-studio|compilation-template|compilation-media/);
  assert.doesNotMatch(packageJson, /capcut:compilation/);
  assert.doesNotMatch(artifactService, /"compilation"/);
  assert.doesNotMatch(nativeCatalog, /capcut\.compilation|"compilation"\s*,/);

  for (const file of [
    "app/components/capcut-compilation-builder.tsx",
    "app/domain/compilation.ts",
    "tools/capcut-compilation-service.mjs",
    "tools/capcut-compilation-native-runner.mjs",
  ]) {
    assert.equal(existsSync(new URL(file, root)), false, `${file} must be deleted`);
  }

  assert.match(api, /api\/capcut\/frame-animation\/projects/);
  assert.match(proxy, /LOCAL_CAPCUT_URL/);
  assert.match(proxy, /Le service CapCut local est indisponible/);
});
