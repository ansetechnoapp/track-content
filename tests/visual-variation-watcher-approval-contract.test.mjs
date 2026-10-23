import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { scriptDesktopApprovalEnvironment } from "../tools/agent-script-runner.mjs";
import { getAgentScript } from "../tools/agent-script-registry.mjs";
import { validateVisualVariationDesktopApproval } from "../tools/capcut-visual-variation-native-runner.mjs";

test("Desktop approval env is neutralized by default and passed only to the matching script and project", async () => {
  const approvedAt = "2026-10-03T12:34:56.000Z";
  const approval = {
    approvedBy: "desktop-user",
    approvalId: "approval-1",
    scriptId: "capcut.visual-variation-watch-start",
    projectId: "project-1",
    approvedAt,
  };
  const start = getAgentScript("capcut.visual-variation-watch-start");
  const stop = getAgentScript("capcut.visual-variation-watch-stop");
  assert.ok(start?.desktopApprovalOnly);
  assert.ok(stop?.desktopApprovalOnly);
  assert.deepEqual(scriptDesktopApprovalEnvironment(start, approval, "project-1"), {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "approval-1",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "capcut.visual-variation-watch-start",
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "project-1",
    TRACK_AGENT_DESKTOP_APPROVED_AT: approvedAt,
  });

  const stopApproval = { ...approval, scriptId: stop.id };
  assert.deepEqual(scriptDesktopApprovalEnvironment(stop, stopApproval, "project-1"), {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "approval-1",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: stop.id,
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "project-1",
    TRACK_AGENT_DESKTOP_APPROVED_AT: approvedAt,
  });

  const otherWrite = getAgentScript("capcut.visual-variation-mirror");
  const neutralized = {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "",
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "",
    TRACK_AGENT_DESKTOP_APPROVED_AT: "",
  };
  assert.deepEqual(scriptDesktopApprovalEnvironment(otherWrite, approval, "project-1"), neutralized);
  assert.deepEqual(scriptDesktopApprovalEnvironment(start, null, "project-1"), neutralized);
  assert.deepEqual(scriptDesktopApprovalEnvironment(start, { ...approval, scriptId: stop.id }, "project-1"), neutralized);
  assert.deepEqual(scriptDesktopApprovalEnvironment(start, approval, "project-other"), neutralized);
  assert.deepEqual(scriptDesktopApprovalEnvironment(otherWrite, {
    ...approval, scriptId: otherWrite.id,
  }, "project-1"), {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "approval-1",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: otherWrite.id,
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "project-1",
    TRACK_AGENT_DESKTOP_APPROVED_AT: "",
  });

  const approvedAtMs = Date.parse(approvedAt);
  const childEnvironment = scriptDesktopApprovalEnvironment(start, approval, "project-1");
  assert.deepEqual(validateVisualVariationDesktopApproval(childEnvironment, start.id, "project-1", approvedAtMs), {
    approvalId: "approval-1",
    approvedAtMs,
  });
  assert.throws(() => validateVisualVariationDesktopApproval(childEnvironment, start.id, "project-1", approvedAtMs + 10 * 60 * 1_000 + 1), /a expiré/u);
  assert.throws(() => validateVisualVariationDesktopApproval({
    ...childEnvironment, TRACK_AGENT_DESKTOP_APPROVED_AT: new Date(approvedAtMs + 2_000).toISOString(),
  }, start.id, "project-1", approvedAtMs), /absente ou a expiré/u);
  assert.throws(() => validateVisualVariationDesktopApproval(childEnvironment, start.id, "project-other", approvedAtMs), /confirmation Desktop récente/u);

  const stopEnvironment = scriptDesktopApprovalEnvironment(stop, stopApproval, "project-1");
  assert.deepEqual(validateVisualVariationDesktopApproval(stopEnvironment, stop.id, "project-1", approvedAtMs), {
    approvalId: "approval-1",
    approvedAtMs,
  });
  assert.throws(() => validateVisualVariationDesktopApproval(stopEnvironment, stop.id, "project-1", approvedAtMs + 10 * 60 * 1_000 + 1), /a expiré/u);
  assert.throws(() => validateVisualVariationDesktopApproval({
    ...stopEnvironment, TRACK_AGENT_DESKTOP_APPROVED_AT: new Date(approvedAtMs + 2_000).toISOString(),
  }, stop.id, "project-1", approvedAtMs), /absente ou a expiré/u);

  const [runnerSource, watcherSource] = await Promise.all([
    readFile(new URL("../tools/agent-script-runner.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut-visual-variation-native-runner.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(runnerSource, /\.\.\.scriptDesktopApprovalEnvironment\(script, run\.humanApproval, run\.projectId\)/u);
  assert.match(watcherSource, /return validateVisualVariationDesktopApproval\(env, scriptId, projectId\)/u);
  assert.match(watcherSource, /desktopApproval\(env, "capcut\.visual-variation-watch-stop", context\.projectId\);\s+const service\s+= visualVariationWatcherServiceStatusAt\(dataRoot\);\s+const previous\s+= readVisualVariationWatcherAt\(dataRoot, context\.projectId\);\s+const pendingAppend\s+= previous\?\.status === "processing";\s+const pendingResourceAdmission\s+= previous\?\.status === "waiting-resources";\s+const watcher\s+= requestVisualVariationWatcherStopAt/u);
});

test("watch-start rejects approval expired during CapCut inspection before durable configuration", async () => {
  const approvedAt = "2026-10-03T12:34:56.000Z";
  const approvedAtMs = Date.parse(approvedAt);
  const scriptId = "capcut.visual-variation-watch-start";
  const env = {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "approval-1",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: scriptId,
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "project-1",
    TRACK_AGENT_DESKTOP_APPROVED_AT: approvedAt,
  };
  assert.deepEqual(validateVisualVariationDesktopApproval(env, scriptId, "project-1", approvedAtMs), {
    approvalId: "approval-1",
    approvedAtMs,
  });

  // Model project inspection finishing just beyond the 10-minute approval window.
  const inspectionCompletedAtMs = approvedAtMs + 10 * 60 * 1_000 + 1;
  assert.throws(() => validateVisualVariationDesktopApproval(env, scriptId, "project-1", inspectionCompletedAtMs), /a expiré/u);

  const watcherSource = await readFile(new URL("../tools/capcut-visual-variation-native-runner.mjs", import.meta.url), "utf8");
  const watchStart = watcherSource.indexOf('const report = await inspectVisualVariationProject(context.draftId);', watcherSource.indexOf('if (args.action.startsWith("watch-"))'));
  const configurationApproval = watcherSource.indexOf('const configurationApproval = desktopApproval(env, "capcut.visual-variation-watch-start", context.projectId);', watchStart);
  const configureWatcher = watcherSource.indexOf("const watcher = configureVisualVariationWatcherAt(dataRoot, context, mediaIds, configurationApproval);", configurationApproval);
  assert.ok(watchStart >= 0 && configurationApproval > watchStart && configureWatcher > configurationApproval,
    "la confirmation est revérifiée après l’inspection CapCut et avant la configuration durable");
});
