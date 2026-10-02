import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";

import {
  createNativeProjectDossier,
  projectIdForTitle,
  validateTitle,
} from "../tools/project-dossier-desktop-runner.mjs";

const approvalEnvironment = [
  "TRACK_AGENT_DESKTOP_APPROVAL_ID",
  "TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID",
  "TRACK_AGENT_SCRIPT_ID",
  "TRACK_AGENT_SCRIPT_PROJECT_ID",
  "TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID",
  "TRACK_AGENT_SCRIPT_RUN_ID",
  "TRACK_CONTENT_RESOURCE_LEASE",
];

async function withEnvironment(values, callback) {
  const previous = new Map(approvalEnvironment.map((key) => [key, process.env[key]]));
  try {
    for (const key of approvalEnvironment) {
      if (Object.hasOwn(values, key)) process.env[key] = values[key];
      else delete process.env[key];
    }
    await callback();
  } finally {
    for (const [key, value] of previous) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  }
}

test("Desktop project creation validates exact title and deterministic projectId", () => {
  const title = "Projet Desktop de test";
  validateTitle(title);
  assert.equal(projectIdForTitle(title), `desktop-${createHash("sha256").update(title, "utf8").digest("hex").slice(0, 32)}`);
  assert.throws(() => validateTitle(` ${title}`), /titre exact/);
  assert.throws(() => validateTitle(`${title}\nSuite`), /titre exact/);
});

test("Desktop project creation refuses without a recent GUI approval", async () => {
  await withEnvironment({}, async () => {
    await assert.rejects(
      createNativeProjectDossier({ title: "Projet sans approbation" }),
      /confirmation récente de l’action native dans Track Content Desktop/,
    );
  });
});

test("Desktop project creation requires the registered 512 MiB lease and locks", async () => {
  const base = {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "approval-test",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "desktop.project-dossier-create",
    TRACK_AGENT_SCRIPT_ID: "desktop.project-dossier-create",
    TRACK_AGENT_SCRIPT_PROJECT_ID: "desktop-test",
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "desktop-test",
    TRACK_AGENT_SCRIPT_RUN_ID: "run-test",
  };
  const lease = (memoryMiB, locks) => JSON.stringify({
    id: "lease-test",
    resources: { memoryMiB, cpuThreads: 1, locks },
  });
  await withEnvironment({
    ...base,
    TRACK_CONTENT_RESOURCE_LEASE: lease(256, ["capcut-write", "project-write", "project-dossier-index"]),
  }, async () => {
    await assert.rejects(
      createNativeProjectDossier({ title: "Projet bail trop petit" }),
      /bail partagé de 512 Mio/,
    );
  });
  await withEnvironment({
    ...base,
    TRACK_CONTENT_RESOURCE_LEASE: lease(512, ["capcut-write", "project-dossier-index"]),
  }, async () => {
    await assert.rejects(
      createNativeProjectDossier({ title: "Projet sans verrou" }),
      /bail partagé de 512 Mio/,
    );
  });
});
