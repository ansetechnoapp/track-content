import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../", import.meta.url);
const read = (file) => readFile(new URL(file, root), "utf8");

test("la compilation rapide est exposée comme un parcours court sur /tools", async () => {
  const [configuration, modules, workspace, component, service, server, api, proxy, styles] = await Promise.all([
    read("app/components/studio-shell-configuration.tsx"),
    read("app/components/studio-shell-modules.tsx"),
    read("app/components/studio-tool-workspace.tsx"),
    read("app/components/capcut-compilation-builder.tsx"),
    read("tools/capcut-compilation-service.mjs"),
    read("tools/speech-removal-server.mjs"),
    read("app/store/api.ts"),
    read("app/api/capcut/[...segments]/route.ts"),
    read("app/globals.css"),
  ]);
  assert.match(configuration, /compilation: \{ label: "Compilation rapide"/);
  assert.match(modules, /const loadCapCutCompilationBuilder = \(\) => import\("\.\/capcut-compilation-builder"\)/);
  assert.match(workspace, /case "compilation":[\s\S]*?<CapCutCompilationBuilder/);
  assert.match(component, /Créer une compilation en un clic/);
  assert.match(component, /Copie CapCut prête/);
  assert.match(component, /Enregistrer mon modèle/);
  assert.match(component, /useCompilationJobQuery/);
  assert.match(component, /reportFailure/);
  assert.match(component, /<ToolsQueryError title="Lecture du projet CapCut impossible"[\s\S]*?onRetry=\{\(\) => void refetchReport\(\)\}/);
  assert.match(component, /if \(reportLoading \|\| reportFailure\)/);
  assert.match(component, /jobBusy/);
  assert.match(component, /projectId: studioProjectId/);
  assert.match(component, /Créer la compilation/);
  assert.match(service, /createCompilationJob/);
  assert.match(service, /renderJob/);
  assert.match(service, /cloneSpeechCapcutProject/);
  assert.match(service, /buildCompilationTimeline/);
  assert.match(service, /Le projet Studio actif est obligatoire/);
  assert.match(service, /cleanupCompilationCopy/);
  assert.match(service, /copyRecoveryPath/);
  assert.match(service, /persistedJob/);
  assert.match(service, /progress = 0\.55/);
  assert.doesNotMatch(service, /ffmpeg-static|runLocalCommand/);
  assert.match(server, /\/api\/capcut\/compilation\/jobs/);
  assert.match(api, /useCreateCompilationJobMutation/);
  assert.match(api, /useCompilationJobQuery/);
  assert.match(api, /api\/capcut\/frame-animation\/projects/);
  assert.match(proxy, /LOCAL_CAPCUT_URL/);
  assert.match(proxy, /Le service CapCut local est indisponible/);
  assert.match(styles, /\.compilation-studio/);
});
