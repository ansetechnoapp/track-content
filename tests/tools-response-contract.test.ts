import assert from "node:assert/strict";
import test from "node:test";
import { parseToolArtifactListResponse, parseToolArtifactResponse } from "../backend/domain/tools-workspace.ts";

const timestamp = "2026-10-07T12:00:00.000Z";

function artifact() {
  return {
    artifactId: "voice-audition-1",
    projectId: "project-1",
    toolId: "voice",
    name: "Audition · voix A",
    kind: "audio",
    mimeType: "audio/mpeg",
    data: { audioUrl: "/output/audition.mp3", audit: { durationSeconds: 4.2 } },
    prompt: "Texte de démonstration",
    review: { status: "pending", groupId: "batch-1", choiceId: "voice-a", requestedAt: timestamp },
    metadata: { action: "voice-audition", reviewGroupId: "batch-1", extra: { source: "local" } },
    createdAt: timestamp,
    updatedAt: timestamp,
    downloadUrl: "/api/tools/artifacts/voice-audition-1?projectId=project-1",
  };
}

test("tool artifact response parsers accept service fields and persisted JSON metadata", () => {
  const item = artifact();
  assert.deepEqual(parseToolArtifactListResponse({ artifacts: [item] }), [item]);
  assert.deepEqual(parseToolArtifactResponse({ artifact: item }), item);
});

test("tool artifact response parsers reject malformed envelopes and rows", () => {
  assert.throws(() => parseToolArtifactListResponse({}), /artifacts/);
  assert.throws(() => parseToolArtifactListResponse({ artifacts: [{ ...artifact(), toolId: "unknown" }] }), /artifacts\[0\]\.toolId/);
  const missingData = artifact() as Record<string, unknown>;
  delete missingData.data;
  assert.throws(() => parseToolArtifactResponse({ artifact: missingData }), /artifact\.data/);
  assert.throws(() => parseToolArtifactResponse({ artifact: { ...artifact(), downloadUrl: undefined } }), /artifact\.downloadUrl/);
});
