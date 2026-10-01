import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

import { appendCapcutCaptionTrackData } from "../tools/capcut-caption-conversion-service.mjs";
import { createVerifiedBackup, parseArgs } from "../tools/capcut-caption-native-runner.mjs";
import { startAgentScript } from "../tools/agent-script-runner.mjs";

test("native caption runner accepts only a closed action and one exact draft id", () => {
  assert.deepEqual(parseArgs(["--action", "preflight", "--draft-id", "draft-123"]), {
    action: "preflight",
    draftId: "draft-123",
  });
  assert.throws(() => parseArgs(["--action", "apply; whoami", "--draft-id", "draft-123"]), /preflight ou apply/);
  assert.throws(() => parseArgs(["--action", "apply", "--draft-id", "..\\outside"]), /draft-id/);
  assert.throws(() => parseArgs(["--action", "preflight", "--draft-id", "draft-123", "--unknown", "x"]), /Option inconnue/);
  assert.throws(() => parseArgs(["--action", "preflight", "--action", "apply", "--draft-id", "draft-123"]), /répétée/);
});

test("caption conversion runner reuses the existing idempotent track engine", () => {
  const source = {
    version: 360000,
    materials: { texts: [{ id: "pro-caption", type: "subtitle", content: "Bonjour", recognize_task_id: "recognition-1" }] },
    tracks: [{ type: "text", segments: [{ id: "pro-segment", material_id: "pro-caption", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const first = appendCapcutCaptionTrackData(source, { draftId: "draft-123" });
  const second = appendCapcutCaptionTrackData(first.data, { draftId: "draft-123" });
  assert.equal(first.created, true);
  assert.equal(first.data.tracks.length, 2);
  assert.equal(first.data.tracks[0].segments[0].visible, false);
  assert.equal(first.data.tracks[1].type, "text");
  assert.equal(second.created, false);
  assert.equal(second.idempotent, true);
  assert.deepEqual(second.data, first.data);
});

test("caption write cannot start from the command runner without a matching Desktop approval", async () => {
  await assert.rejects(() => startAgentScript({
    owner: "terminal",
    projectId: "project-a",
    scriptId: "capcut.caption-conversion-apply",
    inputs: { draftId: "draft-123" },
  }), /confirmation récente dans Track Content Desktop/);
});

test("native caption backup copies every timeline mirror, verifies bytes, and never overwrites a backup", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-caption-backup-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const projectPath = path.join(root, "capcut-project");
  const dataDir = path.join(root, "desktop-data");
  const firstBytes = Buffer.from('{"version":360000,"tracks":[],"materials":{}}\n');
  const secondBytes = Buffer.from('{"version":360000,"tracks":[{"type":"audio"}],"materials":{}}\n');
  await mkdir(projectPath, { recursive: true });
  const firstPath = path.join(projectPath, "draft_content.json");
  const secondPath = path.join(projectPath, "template-2.tmp");
  await writeFile(firstPath, firstBytes);
  await writeFile(secondPath, secondBytes);
  const digest = createHash("sha256");
  digest.update("draft_content.json"); digest.update(firstBytes);
  digest.update("template-2.tmp"); digest.update(secondBytes);
  const preflight = { projectPath, name: "Synthetic", sourceFingerprint: digest.digest("hex") };
  const operationId = "caption-conversion-123e4567-e89b-42d3-a456-426614174000";
  const backup = await createVerifiedBackup(preflight, "draft-123", operationId, {
    dataDir,
    revalidate: async () => ({ sourceFingerprint: preflight.sourceFingerprint, capcut: { open: false } }),
  });
  assert.equal(await readFile(path.join(backup.backupDirectory, "draft_content.json"), "utf8"), firstBytes.toString("utf8"));
  assert.equal(await readFile(path.join(backup.backupDirectory, "template-2.tmp"), "utf8"), secondBytes.toString("utf8"));
  assert.equal(backup.manifest.files.length, 2);
  await assert.rejects(() => createVerifiedBackup(preflight, "draft-123", operationId, {
    dataDir,
    revalidate: async () => ({ sourceFingerprint: preflight.sourceFingerprint, capcut: { open: false } }),
  }));
});
