import assert from "node:assert/strict";
import test from "node:test";

import { buildRequest, parseArgs, validateReceipt } from "../tools/studio-broll-assemble.mjs";
import { AGENT_SCRIPTS, getAgentScript } from "../tools/agent-script-registry.mjs";

const baseArgs = [
  "--project-id", "project-00000001",
  "--composition-id", "composition-00000001",
  "--target-track", "track-v2",
  "--duration-seconds", "30",
  "--strategy", "voice_sync",
];

test("B-roll script builds an Agent-First Studio command", () => {
  const input = parseArgs([...baseArgs, "--source-media-paths", "C:\\media\\forest.mp4\nC:\\media\\road.mov"]);
  const request = buildRequest(input);
  assert.equal(request.expected_project_id, "project-00000001");
  assert.equal(request.command.action, "studio_assemble_broll");
  assert.deepEqual(request.command.strategy, { mode: "voice_sync" });
  assert.deepEqual(request.command.source_media_paths, ["C:\\media\\forest.mp4", "C:\\media\\road.mov"]);
  assert.equal(request.command.start_us, -1);
  assert.equal(request.command.duration_us, 30_000_000);
});

test("B-roll script validates cadence and rejects incomplete commands", () => {
  const input = parseArgs([...baseArgs.slice(0, -2), "--strategy", "cadence_us", "--cadence-seconds", "1.5"]);
  assert.deepEqual(input.strategy, { mode: "cadence_us", cadence_us: 1_500_000 });
  assert.throws(() => parseArgs(baseArgs.slice(0, -2)), /Valeur requise/u);
  assert.throws(() => parseArgs([...baseArgs, "--strategy", "tempo-magique"]), /strategy/u);
});

test("B-roll script accepts a valid applied timeline receipt", () => {
  const input = parseArgs(baseArgs);
  const desktopReceipt = {
    status: "completed",
    result: {
      status: "applied",
      project_id: input.projectId,
      composition_id: input.compositionId,
      target_track_id: input.targetTrackId,
      start_us: 5_000_000,
      end_us: 7_400_000,
      inserted_clip_count: 1,
      undo_available: true,
      clips: [{
        clip_id: "clip-broll-1",
        asset_id: "asset-broll-1",
        start_us: 5_000_000,
        source_in_us: 500_000,
        duration_us: 2_400_000,
      }],
    },
  };
  assert.equal(validateReceipt(desktopReceipt, input), desktopReceipt);
  assert.throws(() => validateReceipt({ ...desktopReceipt, result: { ...desktopReceipt.result, undo_available: false } }, input), /transaction timeline valide/u);
});

test("registry exposes B-roll as a separate approved action and keeps CapCut compilation", () => {
  const script = getAgentScript("studio.broll-assemble");
  assert.ok(script);
  assert.equal(script.family, "Montage vidéo · Assemblage");
  assert.equal(script.timeoutSeconds, 180);
  assert.equal(script.desktopApprovalOnly, true);
  assert.equal(script.conversationApprovalAllowed, true);
  assert.deepEqual(
    script.inputs.filter((entry) => entry.required).map((entry) => entry.id),
    ["projectId", "compositionId", "targetTrack", "durationSeconds", "strategy"],
  );
  for (const id of ["capcut.compilation-inspect", "capcut.compilation-preflight", "capcut.compilation-run"]) {
    assert.equal(AGENT_SCRIPTS.some((entry) => entry.id === id), true);
  }
});
