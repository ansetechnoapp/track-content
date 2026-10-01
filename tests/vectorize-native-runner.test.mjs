import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { parseArgs, resolveDesktopPython, verifyDesktopLinkAt } from "../tools/vectorize-native-runner.mjs";
import { getAgentScript } from "../tools/agent-script-registry.mjs";

async function withDesktopDatabase(callback) {
  const dataDir = await mkdtemp(path.join(tmpdir(), "track-content-vectorize-desktop-"));
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
  database.exec(`
    CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL, current_revision INTEGER NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links (project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL UNIQUE, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
    INSERT INTO projects VALUES ('project-a', 'Projet A', 4, NULL);
    INSERT INTO capcut_links VALUES ('project-a', 'draft-a', 'Projet A', 'Projet A');
  `);
  database.close();
  try { await callback(dataDir); }
  finally { await rm(dataDir, { recursive: true, force: true }); }
}

const contextArgs = ["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A", "--expected-revision", "4"];

test("Vectorize Desktop resolves Python from the packaged runtime instead of the repository venv", () => {
  assert.equal(
    resolveDesktopPython("C:\\Program Files\\Track Content\\runtime"),
    path.resolve("C:\\Program Files\\Track Content\\runtime\\python\\python.exe"),
  );
  assert.doesNotMatch(resolveDesktopPython("C:\\Program Files\\Track Content\\runtime"), /\.venv-video-tools/i);
});

test("Vectorize runner accepts only closed actions and validated context", () => {
  const result = parseArgs(["--action", "preflight", ...contextArgs, "--source-media-id", "photo-1", "--profile", "logo"]);
  assert.deepEqual(result, {
    action: "preflight", projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", expectedRevision: 4,
    sourceMediaId: "photo-1", profile: "logo", prompt: "", jobId: "",
  });
  assert.throws(() => parseArgs(["--action", "run", ...contextArgs]), /image du brouillon/);
  assert.throws(() => parseArgs(["--action", "preflight", ...contextArgs, "--source-media-id", "photo-1", "--profile", "unknown"]), /Profil Vectorize inconnu/);
  assert.throws(() => parseArgs(["--action", "preflight", ...contextArgs, "--source-media-id", "photo-1", "--prompt", "x".repeat(601)]), /600 caractères/);
  assert.throws(() => parseArgs(["--action", "export", ...contextArgs, "--job-id", "invalid"]), /job Vectorize terminé/);
  assert.throws(() => parseArgs(["--action", "shell", ...contextArgs]), /Action Vectorize attendue/);
  assert.throws(() => parseArgs(["--action", "sources", ...contextArgs, "--unknown", "value"]), /Argument Vectorize refusé/);
});

test("Vectorize runner enforces the exact Desktop project, draft, title and revision", async () => {
  await withDesktopDatabase(async (dataDir) => {
    const expected = { projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", expectedRevision: 4 };
    assert.deepEqual(verifyDesktopLinkAt(dataDir, expected), { ...expected });
    assert.throws(() => verifyDesktopLinkAt(dataDir, { ...expected, draftId: "other-draft" }), /liaison Desktop\/CapCut/);
    assert.throws(() => verifyDesktopLinkAt(dataDir, { ...expected, projectTitle: "Projet A similaire" }), /titres.*exactement/);
    assert.throws(() => verifyDesktopLinkAt(dataDir, { ...expected, expectedRevision: 3 }), /révision.*changé/);
  });
});

test("Vectorize actions keep rendering and CapCut export behind Desktop approval and resource leases", () => {
  const preflight = getAgentScript("vectorize.preflight");
  const render = getAgentScript("vectorize.run");
  const exportTrack = getAgentScript("vectorize.export");
  assert.ok(preflight && render && exportTrack);
  assert.equal(preflight.risk, "read");
  assert.equal(preflight.desktopApprovalOnly, undefined);
  assert.equal(render.desktopApprovalOnly, true);
  assert.equal(render.gracefulCancellation, true);
  assert.deepEqual(render.resources, { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });
  assert.equal(exportTrack.desktopApprovalOnly, true);
  assert.deepEqual(exportTrack.resources, { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] });
  assert.ok(render.inputs.some((input) => input.id === "expectedRevision" && input.hidden));
});

test("Vectorize cancellation reaches the persistent job and its child process tree", async () => {
  const [runner, service] = await Promise.all([
    readFile(new URL("../tools/vectorize-native-runner.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/vectorize-service.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(runner, /TRACK_AGENT_CANCEL_FILE/u);
  assert.match(runner, /cancelVectorizeJob\(created\.jobId, ownerId\)/u);
  assert.match(service, /export async function cancelVectorizeJob/u);
  assert.match(service, /jobControllers\.get\(jobId\)/u);
  assert.match(service, /terminateProcessTree\(child\)/u);
});
