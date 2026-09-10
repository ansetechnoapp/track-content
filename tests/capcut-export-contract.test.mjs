import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { auditCapcutExportPlan, repairCapcutExportPlan } from "../tools/capcut-export-service.mjs";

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

test("the senior plan audit rejects overlaps and missing media before FFmpeg", () => {
  const plan = {
    duration: 4,
    width: 720,
    height: 1280,
    fps: 30,
    sourcePaths: ["C:/definitely-missing-capcut-source.mp4"],
    videoSegments: [{ sourcePath: "C:/definitely-missing-capcut-source.mp4", speed: 1 }],
    audioSegments: [],
    blockers: [],
    timeline: [
      { kind: "video", targetStart: 0, targetDuration: 3, sourcePath: "C:/definitely-missing-capcut-source.mp4", speed: 1 },
      { kind: "video", targetStart: 2, targetDuration: 2, sourcePath: "C:/definitely-missing-capcut-source.mp4", speed: 1 },
    ],
  };
  const audit = auditCapcutExportPlan(plan);
  assert.equal(audit.status, "failed");
  assert.ok(audit.errors.some((message) => /manquant|introuvable/i.test(message)));
  assert.ok(audit.checks.some((check) => check.name === "timeline-coverage" && check.status === "failed"));
});

test("the exporter records automatic-repair and output-audit contracts", async () => {
  const service = await readFile(new URL("../tools/capcut-export-service.mjs", import.meta.url), "utf8");
  assert.match(service, /MAX_AUTO_REPAIRS/);
  assert.match(service, /auditCapcutExportPlan/);
  assert.match(service, /auditCapcutExportOutput/);
  assert.match(service, /Correction automatique/);
  assert.match(service, /attemptCount/);
  assert.match(service, /full-decode/);
  assert.match(service, /sourceFingerprint/);
  assert.match(service, /hydratePersistedJob/);
});

test("the deep audit separates safe numeric repairs from creative blockers", () => {
  const sourcePath = `${process.cwd()}\\package.json`;
  const plan = {
    duration: 2,
    width: 720,
    height: 1280,
    fps: 30,
    sourcePaths: [sourcePath],
    videoSegments: [{ sourcePath, targetStart: -0.01, targetDuration: 1, sourceStart: -0.01, sourceDuration: 1.01, speed: 1 }],
    audioSegments: [],
    textSegments: [],
    blockers: [],
    timeline: [{ kind: "video", sourcePath, targetStart: -0.01, targetDuration: 1, sourceStart: -0.01, sourceDuration: 1.01, speed: 1 }, { kind: "gap", targetStart: 1, targetDuration: 1 }],
  };
  const sourceMetadata = new Map([[sourcePath, { readable: true, hasVideo: true, hasAudio: false, duration: 1, width: 720, height: 1280 }]]);
  const audit = auditCapcutExportPlan(plan, sourceMetadata);
  assert.equal(audit.status, "failed");
  assert.equal(audit.autoRepairable, true);
  const repaired = repairCapcutExportPlan(plan, sourceMetadata);
  assert.equal(repaired.unresolved.length, 0);
  assert.ok(repaired.corrections.length >= 2);
  assert.equal(auditCapcutExportPlan(repaired.plan, sourceMetadata).status, "passed");
});

test("the deep audit never marks a proprietary CapCut feature as automatically repairable", () => {
  const plan = {
    duration: 1,
    width: 720,
    height: 1280,
    fps: 30,
    sourcePaths: [],
    videoSegments: [],
    audioSegments: [],
    textSegments: [],
    timeline: [{ kind: "gap", targetStart: 0, targetDuration: 1 }],
    blockers: ["Un effet CapCut propriétaire est actif."],
  };
  const audit = auditCapcutExportPlan(plan);
  assert.equal(audit.status, "failed");
  assert.equal(audit.autoRepairable, false);
  assert.ok(audit.errors.some((message) => /propriétaire/i.test(message)));
});
