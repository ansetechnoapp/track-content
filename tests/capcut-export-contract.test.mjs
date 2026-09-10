import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("the CapCut exporter is wired through the local service and RTK Query", async () => {
  const [service, server, api, component, shell, session] = await Promise.all([
    readFile(new URL("../tools/capcut-export-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/store/api.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/capcut-export-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8"),
  ]);

  assert.match(service, /export async function preflightCapcutExport/);
  assert.match(service, /export async function startCapcutExport/);
  assert.match(service, /rightsConfirmed/);
  assert.match(service, /proprietary|Pro/i);
  assert.match(server, /capcutExportPreflightMatch/);
  assert.match(server, /capcutExportFileMatch/);
  assert.match(api, /useCapcutExportPreflightQuery/);
  assert.match(api, /useStartCapcutExportMutation/);
  assert.match(component, /Pas de contournement Pro/);
  assert.match(component, /Je confirme avoir le droit/);
  assert.match(component, /Télécharger le MP4 vérifié/);
  assert.match(shell, /CapCutExportStudio/);
  assert.match(shell, /Exporter un projet CapCut/);
  assert.match(session, /\| "export"/);
});

test("the local exporter exposes a safe preview and a separate download response", async () => {
  const [service, component] = await Promise.all([
    readFile(new URL("../tools/capcut-export-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/components/capcut-export-studio.tsx", import.meta.url), "utf8"),
  ]);
  assert.match(service, /\/file` : ""/);
  assert.match(component, /src=\{job\.downloadUrl\}/);
  assert.match(component, /\$\{job\.downloadUrl\}\?download=1/);
});
