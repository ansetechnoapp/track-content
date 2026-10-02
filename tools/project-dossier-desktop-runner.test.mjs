import assert from "node:assert/strict";
import test from "node:test";

import { createNativeProjectDossier, projectIdForTitle, validateTitle } from "./project-dossier-desktop-runner.mjs";

test("native project IDs are deterministic and titles remain exact", () => {
  validateTitle("Projet exact");
  assert.equal(projectIdForTitle("Projet exact"), projectIdForTitle("Projet exact"));
  assert.notEqual(projectIdForTitle("Projet exact"), projectIdForTitle("projet exact"));
  assert.throws(() => validateTitle(" Projet exact"), /titre exact/);
  assert.throws(() => validateTitle("Projet\nexact"), /titre exact/);
  assert.throws(() => validateTitle("x".repeat(121)), /titre exact/);
});

test("native project creation requires a fresh Desktop approval before local writes", async () => {
  const names = [
    "TRACK_AGENT_DESKTOP_APPROVAL_ID", "TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID",
    "TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID", "TRACK_AGENT_SCRIPT_ID", "TRACK_AGENT_SCRIPT_RUN_ID",
    "TRACK_AGENT_SCRIPT_PROJECT_ID", "TRACK_CONTENT_RESOURCE_LEASE",
  ];
  const previous = new Map(names.map((name) => [name, process.env[name]]));
  try {
    for (const name of names) delete process.env[name];
    await assert.rejects(createNativeProjectDossier({ title: "Projet de test", metadata: {} }), /confirmation récente/);

    process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID = "approval-test";
    process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = "desktop.project-dossier-create";
    process.env.TRACK_AGENT_SCRIPT_ID = "desktop.project-dossier-create";
    process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID = "project-approved";
    process.env.TRACK_AGENT_SCRIPT_PROJECT_ID = "different-run-project";
    process.env.TRACK_AGENT_SCRIPT_RUN_ID = "run-test";
    process.env.TRACK_CONTENT_RESOURCE_LEASE = JSON.stringify({
      id: "lease-test",
      resources: { memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write", "project-dossier-index", "project-write"] },
    });
    await assert.rejects(createNativeProjectDossier({ title: "Projet de test", metadata: {} }), /confirmation récente/);
  } finally {
    for (const name of names) {
      const value = previous.get(name);
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  }
});
