import test from "node:test";
import assert from "node:assert/strict";

import { parseArgs } from "../tools/capcut-control-native-runner.mjs";

const context = ["--project-id", "project-7", "--draft-id", "draft-7", "--project-title", "Projet 7"];

test("CapCut transition plan accepts a closed read-only action and typed sequence", () => {
  const parsed = parseArgs([
    "--action", "plan", "--target-action", "apply", ...context,
    "--transition-sequence", '["fondu-panneau","balayage-eclat"]',
  ]);
  assert.equal(parsed.action, "plan");
  assert.equal(parsed.targetAction, "apply");
  assert.equal(parsed.projectId, "project-7");
  assert.deepEqual(parsed.transitionSequence, ["fondu-panneau", "balayage-eclat"]);
});

test("CapCut transition runner rejects unknown, repeated, and malformed parameters", () => {
  assert.throws(() => parseArgs(["--action", "plan", "--target-action", "apply", ...context, "--shell", "cmd"]), /Options refusées/);
  assert.throws(() => parseArgs(["--action", "plan", "--action", "apply", "--target-action", "apply", ...context]), /Option répétée/);
  assert.throws(() => parseArgs(["--action", "plan", "--target-action", "apply", ...context, "--transition-sequence", "not-json"]), /tableau JSON/);
  assert.throws(() => parseArgs(["--action", "restore", ...context, "--backup", "backup.json"]), /confirmation Desktop récente/);
  assert.throws(() => parseArgs(["--action", "apply", ...context]), /transition-slug ou transition-sequence/);
  assert.throws(() => parseArgs(["--action", "restore", ...context]), /backup est obligatoire/);
  assert.throws(() => parseArgs(["--action", "plan", "--target-action", "remove-all", ...context, "--transition-slug", "fondu-panneau"]), /remove-all n’accepte/);
  assert.throws(() => parseArgs(["--action", "apply", ...context, "--transition-slug", "fondu-panneau", "--backup", "backup.json"]), /backup n’est utilisable/);
});

test("CapCut transition write requires a matching fresh Desktop approval identity", () => {
  const prior = {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID,
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID,
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID,
  };
  try {
    delete process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID;
    delete process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID;
    delete process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID;
    assert.throws(() => parseArgs(["--action", "apply", ...context, "--transition-slug", "fondu-panneau"]), /confirmation Desktop récente/);
    process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID = "approval-1";
    process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = "capcut.transitions-apply";
    process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID = "project-7";
    assert.equal(parseArgs(["--action", "apply", ...context, "--transition-slug", "fondu-panneau"]).action, "apply");
    process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID = "project-other";
    assert.throws(() => parseArgs(["--action", "apply", ...context, "--transition-slug", "fondu-panneau"]), /confirmation Desktop récente/);
    process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID = "project-7";
    process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = "capcut.transitions-restore";
    assert.equal(parseArgs(["--action", "restore", ...context, "--backup", "backup.json"]).action, "restore");
    process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = "capcut.transitions-remove-all";
    assert.throws(() => parseArgs(["--action", "restore", ...context, "--backup", "backup.json"]), /confirmation Desktop récente/);
    process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = "capcut.transitions-restore";
    const planRestore = parseArgs(["--action", "plan", "--target-action", "restore", ...context, "--backup", "backup.json"]);
    assert.equal(planRestore.action, "plan");
  } finally {
    for (const [key, value] of Object.entries(prior)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  }
});
